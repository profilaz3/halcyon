pub mod control_flow;
pub mod proxy;
pub mod state;

#[cfg(feature = "a11y")]
use crate::platform_specific::SurfaceIdWrapper;
use crate::{
    Control,
    futures::futures::channel::mpsc,
    handlers::{
        ext_background_effect, overlap::OverlapNotifyV1,
        text_input::TextInputManager,
    },
    platform_specific::wayland::{
        handlers::{
            wp_fractional_scaling::FractionalScalingManager,
            wp_viewporter::ViewporterState,
        },
        sctk_event::SctkEvent,
    },
    subsurface_widget::SubsurfaceState,
};

use cctk::{
    cosmic_protocols::corner_radius::v1::client::cosmic_corner_radius_manager_v1::CosmicCornerRadiusManagerV1, toplevel_info::ToplevelInfoState
};
use cctk::{
    sctk::{
        activation::ActivationState,
        compositor::CompositorState,
        globals::GlobalData,
        output::OutputState,
        reexports::{
            calloop::{self, EventLoop},
            client::{
                Connection, Proxy, globals::registry_queue_init,
            },
        },
        registry::RegistryState,
        seat::SeatState,
        session_lock::SessionLockState,
        shell::{WaylandSurface, wlr_layer::LayerShell, xdg::XdgShell},
        shm::Shm,
    },
    toplevel_management::ToplevelManagerState,
};
use state::{FrameStatus, SctkWindow, send_event};
use std::{
    collections::{HashMap, HashSet},
    fmt::Debug,
    sync::Arc,
    task::{Context, Poll, Wake, Waker},
};
use log::error;
use wayland_backend::client::WaylandError;
use wayland_client::globals::GlobalError;
use wayland_protocols::wp::{keyboard_shortcuts_inhibit::zv1::client::zwp_keyboard_shortcuts_inhibit_manager_v1, text_input::zv3::client::zwp_text_input_v3::{ContentHint, ContentPurpose}};
use winit::{dpi::LogicalSize, window::ImePurpose};

use self::state::SctkState;

#[derive(Debug, Default, Clone, Copy)]
pub struct Features {
    // TODO
}

pub struct SctkEventLoop {
    pub(crate) event_loop: EventLoop<'static, SctkState>,
    pub(crate) _features: Features,
    pub(crate) state: SctkState,
}

#[derive(Debug, thiserror::Error)]
enum Error {
    #[error("event loop: {0}")]
    Calloop(calloop::Error),
    #[error("registry: {0}")]
    Global(GlobalError),
    #[error("event dispatch: {0}")]
    Dispatch(wayland_client::DispatchError),
    #[error("display: {0}")]
    Connection(WaylandError),
}

/// Winit reads the display. Wake the layer worker when its own queue
/// receives an event, even if the socket has already been drained.
struct QueueWake(calloop::ping::Ping);

impl Wake for QueueWake {
    fn wake(self: Arc<Self>) {
        self.0.ping();
    }
}

#[derive(Debug)]
pub(crate) struct Worker {
    pub(crate) sender: calloop::channel::Sender<super::Action>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        if let Some(thread) = self.thread.take() {
            // Window wrappers can still have sender clones, so closing
            // the channel alone is insufficient to wake dispatch.
            let _ = self.sender.send(super::Action::Shutdown);
            if thread.join().is_err() {
                log::error!("SCTK dispatch panicked");
            }
        }
    }
}

impl SctkEventLoop {
    pub(crate) fn new(
        winit_event_sender: mpsc::UnboundedSender<Control>,
        proxy: winit::event_loop::EventLoopProxy,
        connection: Connection,
    ) -> Worker {
        let (action_tx, action_rx) = calloop::channel::channel();
        let failure_sender = winit_event_sender.clone();
        let wake = proxy.clone();
        let thread = std::thread::spawn(move || {
            let run = move || -> Result<(), Error> {
                let (globals, mut event_queue) =
                    registry_queue_init(&connection).map_err(Error::Global)?;
                let event_loop = calloop::EventLoop::<SctkState>::try_new()
                    .map_err(Error::Calloop)?;
                let loop_handle = event_loop.handle();

                let qh = event_queue.handle();
                let registry_state = RegistryState::new(&globals);

                _ = loop_handle
                .insert_source(action_rx, |event, _, state| {
                    match event {
                        calloop::channel::Event::Msg(e) => match e {
                            super::Action::Shutdown => state.shutting_down = true,
                            crate::platform_specific::Action::Action(a) => {
                                if let Err(err) = state.handle_action(a) {
                                    log::warn!("{err:?}");
                                }
                            }
                            crate::platform_specific::Action::ResizeWindow(id) => {
                                if let Some((_, v)) = state.windows.iter()
                                    .find(|w| w.id == id)
                                    .map(|w| state.corner_radii.get(&id))
                                    .unwrap_or_default() {
                                    _ = state.handle_action(iced_runtime::platform_specific::wayland::Action::RoundedCorners(id, *v));
                                }
                            }
                            crate::platform_specific::Action::TrackWindow(
                                window,
                                id,
                            ) => {
                                state.windows.push(SctkWindow { window, id });
                                if let Some(v) = state.pending_corner_radius.remove(&id) {
                                    _ = state.handle_action(iced_runtime::platform_specific::wayland::Action::RoundedCorners(id, Some(v)));
                                }
                            }
                            crate::platform_specific::Action::RemoveWindow(
                                id,
                            ) => {
                                // TODO clean up popups matching the window.
                                if let Some(pos) = state
                                    .windows
                                    .iter()
                                    .position(|window| id == window.id)
                                {
                                    let w = state.windows.remove(pos);
                                    for subsurface_id in state
                                        .subsurfaces
                                        .iter()
                                        .enumerate()
                                        .filter_map(|(i, s)| {
                                            (winit::window::WindowId::from_raw(
                                                s.instance.parent.id().as_ptr()
                                                    as usize,
                                            ) == w.window.id())
                                            .then_some(i)
                                        })
                                        .collect::<Vec<_>>()
                                    {
                                        let s = state
                                            .subsurfaces
                                            .remove(subsurface_id);
                                        crate::subsurface_widget::remove_iced_subsurface(
                                            &s.instance.wl_surface,
                                        );
                                        send_event(&state.events_sender, &state.proxy,
                                            SctkEvent::SubsurfaceEvent( crate::sctk_event::SubsurfaceEventVariant::Destroyed(s.instance) )
                                        );
                                    }
                                }
                            }
                            crate::platform_specific::Action::SetCursor(
                                icon,
                            ) => {
                                if let Some(seat) = state.seats.get_mut(0) {
                                    seat.icon = Some(icon);
                                    seat.set_cursor(&state.connection, icon);
                                }
                            }
                            crate::platform_specific::Action::RequestRedraw(
                                id,
                            ) => {
                                if state.id_map.contains_key(&id) {
                                    let status = state.frame_status.entry(id)
                                        .or_insert(FrameStatus::RequestedRedraw);
                                    if matches!(status, FrameStatus::Received) {
                                        *status = FrameStatus::Ready;
                                    }
                                }
                            }
                            crate::platform_specific::Action::Dropped(id) => {
                                _ = state.destroyed.remove(&id.inner());
                            }
                            crate::platform_specific::Action::SetImeAllowed(allowed) => {
                                if let Some(text_input) = state.text_input.as_ref() {
                                    if allowed {
                                        text_input.enable();
                                    } else {
                                        text_input.disable();
                                    }
                                    text_input.commit();
                                }
                            }
                            crate::platform_specific::Action::SetImeCursorArea(x, y, width, height) => {
                                if let Some(text_input) = state.text_input.as_ref() {
                                    text_input.set_cursor_rectangle(x, y, width, height);
                                    text_input.commit();
                                }
                            }
                            crate::platform_specific::Action::SetImePurpose(purpose) => {
                                if let Some(text_input) = state.text_input.as_ref() {
                                    let (hint, purpose) = match purpose {
                                        ImePurpose::Password => (ContentHint::SensitiveData, ContentPurpose::Password),
                                        ImePurpose::Terminal => (ContentHint::None, ContentPurpose::Terminal),
                                        _ => (ContentHint::None, ContentPurpose::Normal),
                                    };
                                    text_input.set_content_type(hint, purpose);
                                    text_input.commit();
                                }
                            }
                            crate::platform_specific::Action::SubsurfaceResize(id, size) => {
                                // reposition the surface
                                if let Some(pos) = state
                                    .subsurfaces
                                    .iter()
                                    .position(|window| id == window.id)
                                {
                                    let subsurface = &mut state.subsurfaces[pos];
                                    let settings = &subsurface.settings;
                                    let mut loc = settings.loc;
                                    let guard = subsurface.common.lock().unwrap();
                                    let size: LogicalSize<f32> = size.to_logical(guard.fractional_scale.unwrap_or(1.));
                                    let half_w = size.width / 2.;
                                    let half_h = size.height / 2.;
                                    match settings.gravity {
                                        wayland_protocols::xdg::shell::client::xdg_positioner::Gravity::None => {
                                            // center on
                                            loc.x -= half_w;
                                            loc.y -= half_h;
                                        },
                                        wayland_protocols::xdg::shell::client::xdg_positioner::Gravity::Top => {
                                            loc.x -= half_w;
                                            loc.y -= size.height;
                                        },
                                        wayland_protocols::xdg::shell::client::xdg_positioner::Gravity::Bottom => {
                                            loc.x -= half_w;
                                        },
                                        wayland_protocols::xdg::shell::client::xdg_positioner::Gravity::Left => {
                                            loc.y -= half_h;
                                            loc.x -= size.width;
                                        },
                                        wayland_protocols::xdg::shell::client::xdg_positioner::Gravity::Right => {
                                            loc.y -= half_h;
                                        },
                                        wayland_protocols::xdg::shell::client::xdg_positioner::Gravity::TopLeft => {
                                            loc.y -= size.height;
                                            loc.x -= size.width;
                                        },
                                        wayland_protocols::xdg::shell::client::xdg_positioner::Gravity::BottomLeft => {
                                            loc.x -= size.width;
                                        },
                                        wayland_protocols::xdg::shell::client::xdg_positioner::Gravity::TopRight => {
                                            loc.y -= size.height;
                                        },
                                        wayland_protocols::xdg::shell::client::xdg_positioner::Gravity::BottomRight => {},
                                        _ => unimplemented!(),
                                    };
                                    subsurface.instance.wl_subsurface.set_position(loc.x as i32, loc.y as i32);

                            }
                                send_event(&state.events_sender, &state.proxy, SctkEvent::SubsurfaceEvent(crate::sctk_event::SubsurfaceEventVariant::Resized(id, size)))},
                        },
                        calloop::channel::Event::Closed => {
                            state.shutting_down = true;
                        }
                    }
                })
                .map_err(|err| Error::Calloop(err.error))?;

                let (ping, source) = calloop::ping::make_ping()
                    .map_err(|err| Error::Calloop(err.into()))?;
                _ = loop_handle
                    .insert_source(source, |_, _, _| {})
                    .map_err(|err| Error::Calloop(err.error))?;
                ping.ping();
                let waker = Waker::from(Arc::new(QueueWake(ping)));
                let mut context = Context::from_waker(&waker);

                let (viewporter_state, fractional_scaling_manager) =
                    match FractionalScalingManager::new(&globals, &qh) {
                        Ok(m) => {
                            let viewporter_state: Option<ViewporterState> =
                                match ViewporterState::new(&globals, &qh) {
                                    Ok(s) => Some(s),
                                    Err(e) => {
                                        error!(
                                            "Failed to initialize viewporter: {}",
                                            e
                                        );
                                        None
                                    }
                                };
                            (viewporter_state, Some(m))
                        }
                        Err(e) => {
                            error!(
                                "Failed to initialize fractional scaling manager: {}",
                                e
                            );
                            (None, None)
                        }
                    };

                let mut state = Self {
                    event_loop,
                    state: SctkState {
                        shutting_down: false,
                        connection,
                        seat_state: SeatState::new(&globals, &qh),
                        output_state: OutputState::new(&globals, &qh),
                        compositor_state: CompositorState::bind(&globals, &qh)
                            .expect("wl_compositor is not available"),
                        shm_state: Shm::bind(&globals, &qh)
                            .expect("wl_shm is not available"),
                        xdg_shell_state: XdgShell::bind(&globals, &qh)
                            .expect("xdg shell is not available"),
                        layer_shell: LayerShell::bind(&globals, &qh).ok(),
                        activation_state: ActivationState::bind(&globals, &qh)
                            .ok(),
                        session_lock_state: SessionLockState::new(
                            &globals, &qh,
                        ),
                        session_lock: None,
                        overlap_notify: OverlapNotifyV1::bind(&globals, &qh)
                            .ok(),
                        toplevel_info: ToplevelInfoState::try_new(
                            &registry_state,
                            &qh,
                        ),
                        corner_radius_manager: registry_state.bind_one::<CosmicCornerRadiusManagerV1, _, _>(
                            &qh,
                            1..=2,
                            (),
                        ).ok(),
                        toplevel_manager: ToplevelManagerState::try_new(
                            &registry_state,
                            &qh,
                        ),
                        inhibitor_manager: registry_state.bind_one::<zwp_keyboard_shortcuts_inhibit_manager_v1::ZwpKeyboardShortcutsInhibitManagerV1, _, _>(
                            &qh,
                            1..=1,
                            (),
                        ).ok(),
                        text_input_manager: TextInputManager::try_new(&registry_state, &qh),
                        ext_background_effect_manager: ext_background_effect::ExtBackgroundEffectManager::new(&globals, &qh).ok(),
                        registry_state,

                        queue_handle: qh,
                        loop_handle,

                        inhibitor: None,
                        inhibited: false,
                        _cursor_surface: None,
                        _multipool: None,
                        seats: Vec::new(),
                        windows: Vec::new(),
                        blur_surfaces: HashMap::new(),
                        corner_radii: HashMap::new(),
                        layer_surfaces: Vec::new(),
                        popups: Vec::new(),
                        lock_surfaces: Vec::new(),
                        subsurfaces: Vec::new(),
                        touch_points: HashMap::new(),
                        sctk_events: Vec::new(),
                        frame_status: HashMap::new(),
                        fractional_scaling_manager,
                        viewporter_state,
                        compositor_updates: Default::default(),
                        events_sender: winit_event_sender,
                        proxy,
                        id_map: Default::default(),
                        to_commit: HashMap::new(),
                        destroyed: HashSet::new(),
                        pending_popup: Default::default(),
                        activation_token_ctr: 0,
                        token_senders: HashMap::new(),
                        overlap_notifications: HashMap::new(),
                        subsurface_state: None,
                        pending_corner_radius: HashMap::new(),
                        text_input: None,
                        preedit: None,
                        pending_delete: None,
                        pending_commit: None,
                        pending_blur: HashMap::new(),
                    },
                    _features: Default::default(),
                };
                let wl_compositor = state
                    .state
                    .registry_state
                    .bind_one(&state.state.queue_handle, 1..=6, GlobalData)
                    .unwrap();
                let wl_subcompositor = state.state.registry_state.bind_one(
                    &state.state.queue_handle,
                    1..=1,
                    GlobalData,
                );
                let wp_viewporter = state.state.registry_state.bind_one(
                    &state.state.queue_handle,
                    1..=1,
                    GlobalData,
                );
                let wl_shm = state
                    .state
                    .registry_state
                    .bind_one(&state.state.queue_handle, 1..=1, GlobalData)
                    .unwrap();
                let wp_dmabuf = state
                    .state
                    .registry_state
                    .bind_one(&state.state.queue_handle, 2..=4, GlobalData)
                    .ok();
                let wp_alpha_modifier = state
                    .state
                    .registry_state
                    .bind_one(&state.state.queue_handle, 1..=1, ())
                    .ok();

                if let (Ok(wl_subcompositor), Ok(wp_viewporter)) =
                    (wl_subcompositor, wp_viewporter)
                {
                    let subsurface_state = SubsurfaceState {
                        wl_compositor,
                        wl_subcompositor,
                        wp_viewporter,
                        wl_shm,
                        wp_dmabuf,
                        wp_alpha_modifier,
                        qh: state.state.queue_handle.clone(),
                        buffers: HashMap::new(),
                        unmapped_subsurfaces: Vec::new(),
                        new_iced_subsurfaces: Vec::new(),
                    };
                    state.state.subsurface_state =
                        Some(subsurface_state.clone());
                    state::send_event(
                        &state.state.events_sender,
                        &state.state.proxy,
                        SctkEvent::Subcompositor(subsurface_state),
                    );
                } else {
                    log::warn!("Subsurfaces not supported.")
                }

                log::info!("SCTK setup complete.");
                loop {
                    match state
                        .state
                        .events_sender
                        .unbounded_send(Control::AboutToWait)
                    {
                        Ok(_) => {}
                        Err(err) => {
                            log::error!(
                                "SCTK failed to send Control::AboutToWait. {err:?}"
                            );
                            if state.state.events_sender.is_closed() {
                                return Ok(());
                            }
                        }
                    }

                    // Flush new layer requests before waiting. The UI may
                    // already be asleep, waiting for a configure event.
                    match event_queue.flush() {
                        Ok(()) => {}
                        Err(WaylandError::Io(err))
                            if err.kind() == std::io::ErrorKind::WouldBlock => {
                        }
                        Err(err) => return Err(Error::Connection(err)),
                    }
                    state
                        .event_loop
                        .dispatch(None, &mut state.state)
                        .map_err(Error::Calloop)?;
                    if state.state.shutting_down {
                        return Ok(());
                    }
                    if let Poll::Ready(Err(err)) = event_queue
                        .poll_dispatch_pending(&mut context, &mut state.state)
                    {
                        return Err(Error::Dispatch(err));
                    }
                    let had_events = !state.state.sctk_events.is_empty();
                    let mut wake_up = had_events;

                    for e in state.state.sctk_events.drain(..) {
                        if let SctkEvent::Winit(id, e) = e {
                            _ = state
                                .state
                                .events_sender
                                .unbounded_send(Control::Winit(id, e));
                        } else {
                            _ =
                                state
                                    .state
                                    .events_sender
                                    .unbounded_send(Control::PlatformSpecific(
                                    crate::platform_specific::Event::Wayland(e),
                                ));
                        }
                    }

                    for s in
                        state
                            .state
                            .layer_surfaces
                            .iter()
                            .map(|s| s.surface.wl_surface())
                            .chain(
                                state
                                    .state
                                    .popups
                                    .iter()
                                    .map(|s| s.popup.wl_surface()),
                            )
                            .chain(
                                state.state.lock_surfaces.iter().map(|s| {
                                    s.session_lock_surface.wl_surface()
                                }),
                            )
                    {
                        let id = s.id();
                        if state
                            .state
                            .frame_status
                            .get(&id)
                            .map(|v| !matches!(v, state::FrameStatus::Ready))
                            .unwrap_or(true)
                            || !state.state.id_map.contains_key(&id)
                        {
                            continue;
                        }
                        wake_up = true;

                        _ = s.frame(&state.state.queue_handle, s.clone());
                        _ = state.state.frame_status.remove(&id);
                        _ = state.state.events_sender.unbounded_send(
                            Control::Winit(
                                winit::window::WindowId::from_raw(
                                    id.as_ptr() as usize
                                ),
                                winit::event::WindowEvent::RedrawRequested,
                            ),
                        );
                    }

                    if wake_up {
                        state.state.proxy.wake_up();
                    }
                }
            };

            // A failed worker leaves every layer frozen. Signal the UI
            // even when failure happens after startup has returned.
            if let Err(err) = run() {
                log::error!("Wayland layer worker failed during {err}");
                let failure = crate::Error::EventLoop(
                    winit::error::EventLoopError::ExitFailure(1),
                );
                if failure_sender
                    .unbounded_send(Control::Crash(failure))
                    .is_ok()
                {
                    wake.wake_up();
                }
            }
        });
        Worker {
            sender: action_tx,
            thread: Some(thread),
        }
    }
}
