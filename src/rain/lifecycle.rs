//! Event-driven power and session observations for effects and temporary windows.
use cosmic::iced::{
    Subscription,
    futures::{SinkExt, Stream, StreamExt, channel::mpsc::Sender},
};
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct State {
    pub ready: bool,
    pub locked: bool,
    pub sleeping: bool,
    pub on_battery: bool,
}
pub fn watch() -> Subscription<State> {
    Subscription::run(feed)
}

const RETRY: std::time::Duration = std::time::Duration::from_secs(30);
const RECONNECT: std::time::Duration = std::time::Duration::from_millis(250);

fn feed() -> impl Stream<Item = State> {
    cosmic::iced::stream::channel(1, async move |mut out| {
        let mut delay = RECONNECT;
        loop {
            let service_changed = watch_bus(&mut out).await.is_ok();
            // Do not run effects while the session is unknown.
            if out.send(State::default()).await.is_err() {
                break;
            }
            if service_changed {
                delay = RECONNECT;
            }
            tokio::time::sleep(delay).await;
            // A missing system bus must not turn into a busy loop.
            delay = (delay * 2).min(RETRY);
        }
    })
}

/// Subscribe before reading properties, including on the first login.
/// If the service is absent at startup, a new owner wakes the observer
/// without waiting for the error retry or a change to preferences.
async fn watch_bus(out: &mut Sender<State>) -> zbus::Result<()> {
    let bus = zbus::Connection::system().await?;
    let manager = zbus::Proxy::new(
        &bus,
        "org.freedesktop.login1",
        "/org/freedesktop/login1",
        "org.freedesktop.login1.Manager",
    )
    .await?;
    let power = zbus::Proxy::new(
        &bus,
        "org.freedesktop.UPower",
        "/org/freedesktop/UPower",
        "org.freedesktop.UPower",
    )
    .await?;
    let mut session_owner = manager.receive_owner_changed().await?;
    let mut power_owner = power.receive_owner_changed().await?;
    let changed = async {
        let live = tokio::select! {
            event = session_owner.next() => event.is_some(),
            event = power_owner.next() => event.is_some(),
        };
        if live {
            Ok(())
        } else {
            Err(zbus::Error::Failure("Session bus disconnected".into()))
        }
    };
    tokio::pin!(changed);
    tokio::select! {
        result = &mut changed => return result,
        _ = observe(&bus, &manager, &power, out) => {}
    }
    if out.send(State::default()).await.is_err() {
        return Ok(());
    }
    // Setup or a property stream failed with the bus still connected.
    // Keep the existing owner subscriptions through the retry interval.
    tokio::select! {
        result = changed => result,
        _ = tokio::time::sleep(RETRY) => Ok(()),
    }
}

async fn observe(
    bus: &zbus::Connection,
    manager: &zbus::Proxy<'_>,
    power: &zbus::Proxy<'_>,
    out: &mut Sender<State>,
) -> zbus::Result<()> {
    // The widget service runs in the user's app slice, which need
    // not belong to a logind session. Resolve the graphical Display
    // session too; PID-only lookup would silently disable rain.
    let path: zbus::zvariant::OwnedObjectPath = match manager
        .call("GetSessionByPID", &(std::process::id(),))
        .await
    {
        Ok(path) => path,
        Err(_) => {
            let user_path: zbus::zvariant::OwnedObjectPath = manager
                .call("GetUser", &(unsafe { libc::geteuid() },))
                .await?;
            let user = zbus::Proxy::new(
                bus,
                "org.freedesktop.login1",
                user_path,
                "org.freedesktop.login1.User",
            )
            .await?;
            let (_, path): (String, zbus::zvariant::OwnedObjectPath) =
                user.get_property("Display").await?;
            path
        }
    };
    let session = zbus::Proxy::new(
        bus,
        "org.freedesktop.login1",
        path,
        "org.freedesktop.login1.Session",
    )
    .await?;

    let mut lock = session.receive_property_changed::<bool>("LockedHint").await;
    let mut sleep = manager.receive_signal("PrepareForSleep").await?;
    let mut battery = power.receive_property_changed::<bool>("OnBattery").await;
    // A missing power service pauses effects, but logind should still
    // dismiss temporary windows on lock and suspend.
    let battery_state = power.get_property::<bool>("OnBattery").await.ok();
    let mut state = State {
        ready: battery_state.is_some(),
        locked: session.get_property("LockedHint").await?,
        sleeping: manager.get_property("PreparingForSleep").await?,
        on_battery: battery_state.unwrap_or(true),
    };
    loop {
        if out.send(state).await.is_err() {
            return Ok(());
        }
        tokio::select! {
            Some(v) = lock.next() => state.locked = v.get().await?,
            Some(v) = sleep.next() => state.sleeping = v.body().deserialize::<bool>()?,
            Some(v) = battery.next() => {
                state.on_battery = v.get().await?;
                state.ready = true;
            }
            else => return Ok(()),
        }
    }
}
