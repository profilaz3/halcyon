//! One AccessKit adapter per live window. The adapter owns the decision
//! to request a tree. With no reader there is no widget traversal or timer.
use crate::Control;
use crate::core::keyboard::{self, Key, key};
use crate::core::widget::{Operation, operation};
use crate::core::{self, Event, Size, mouse, window};
use crate::futures::futures::channel::mpsc;
use crate::runtime::UserInterface;
use iced_accessibility::accesskit::{
    Action, ActionHandler, ActionRequest, ActivationHandler, Affine,
    DeactivationHandler, Node, NodeId, Rect, Role, Tree, TreeId, TreeUpdate,
};
use iced_accessibility::accesskit_winit::Adapter;
use iced_accessibility::{A11yId, A11yNode, A11yTree};
use rustc_hash::FxHashMap;
use std::borrow::Cow;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::window::Window;

/// AccessKit callbacks can run off the UI thread while the event loop sleeps.
#[derive(Clone)]
struct Handler {
    id: window::Id,
    queue: mpsc::UnboundedSender<Control>,
    proxy: EventLoopProxy,
}

impl Handler {
    fn send(&self, message: Control) {
        if self.queue.unbounded_send(message).is_ok() {
            let _ = self.proxy.wake_up();
        }
    }
}

impl ActivationHandler for Handler {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.send(Control::RefreshAccessibility(self.id));
        // A complete first frame is built on the UI thread after layout.
        None
    }
}

impl ActionHandler for Handler {
    fn do_action(&mut self, request: ActionRequest) {
        self.send(Control::Accessibility(self.id, request));
    }
}

impl DeactivationHandler for Handler {
    fn deactivate_accessibility(&mut self) {}
}

// Iced reconstructs a named widget with a fresh numeric ID on each view
// rebuild. Exposing that number makes Orca repeat the focus on every timer
// tick. Match only names and roles from the previous frame in this window.
// Unnamed nodes already retain their numeric IDs through widget diffing.
#[derive(Default)]
struct Names {
    visible: FxHashMap<(Cow<'static, str>, Role), Option<NodeId>>,
}

fn name(node: &A11yNode) -> Option<(Cow<'static, str>, Role)> {
    match node.id() {
        A11yId::Widget(core::id::Id(core::id::Internal::Custom(_, name))) => {
            Some((name.clone(), node.node().role()))
        }
        _ => None,
    }
}

impl Names {
    fn reconcile(&mut self, tree: &A11yTree) -> FxHashMap<NodeId, NodeId> {
        let previous = std::mem::take(&mut self.visible);
        for node in tree.root().iter().chain(tree.children()) {
            if let Some(key) = name(node) {
                // Ambiguous names must not alias either of the controls.
                let _ = self
                    .visible
                    .entry(key)
                    .and_modify(|id| *id = None)
                    .or_insert_with(|| Some(NodeId::from(node.id().clone())));
            }
        }
        let mut aliases = FxHashMap::default();
        for (key, current) in &mut self.visible {
            if let Some(raw) = current
                && let Some(Some(stable)) = previous.get(key)
                && raw != stable
            {
                let _ = aliases.insert(*raw, *stable);
                *raw = *stable;
            }
        }
        aliases
    }

    // Recheck against the current UI. A new view may have been built
    // after the last draw but before the reader's request arrived.
    fn published(&self, node: &A11yNode) -> NodeId {
        name(node)
            .and_then(|key| self.visible.get(&key).copied().flatten())
            .unwrap_or_else(|| NodeId::from(node.id().clone()))
    }
}

fn remap(
    nodes: &mut [(NodeId, Node)],
    focus: &mut NodeId,
    aliases: &FxHashMap<NodeId, NodeId>,
) {
    if aliases.is_empty() {
        return;
    }
    let id = |n: &NodeId| aliases.get(n).copied().unwrap_or(*n);
    let ids = |list: &[NodeId]| list.iter().map(id).collect::<Vec<_>>();
    *focus = id(focus);
    for (key, node) in nodes {
        *key = id(key);
        if !node.children().is_empty() {
            node.set_children(ids(node.children()));
        }
        if !node.labelled_by().is_empty() {
            node.set_labelled_by(ids(node.labelled_by()));
        }
        if !node.described_by().is_empty() {
            node.set_described_by(ids(node.described_by()));
        }
        if !node.controls().is_empty() {
            node.set_controls(ids(node.controls()));
        }
    }
}

pub(crate) struct WindowAdapter {
    root: NodeId,
    adapter: Adapter,
    names: Names,
}

impl WindowAdapter {
    pub(crate) fn new(
        event_loop: &dyn ActiveEventLoop,
        id: window::Id,
        window: &dyn Window,
        queue: mpsc::UnboundedSender<Control>,
    ) -> Self {
        let handler = Handler {
            id,
            queue,
            proxy: event_loop.create_proxy(),
        };
        let adapter = Adapter::with_direct_handlers(
            event_loop,
            window,
            handler.clone(),
            handler.clone(),
            handler,
        );

        Self {
            root: NodeId(core::id::window_node_id()),
            adapter,
            names: Names::default(),
        }
    }

    pub(crate) fn process_event(
        &mut self,
        window: &dyn Window,
        event: &WindowEvent,
    ) {
        self.adapter.process_event(window, event);
    }

    pub(crate) fn draw<M, T, R: core::Renderer>(
        &mut self,
        ui: &mut UserInterface<'_, M, T, R>,
        renderer: &R,
        cursor: mouse::Cursor,
        title: &str,
        size: Size,
        scale: f64,
    ) {
        self.adapter.update_if_active(|| {
            let mut root = Node::new(Role::Window);
            root.set_label(title.to_owned());
            root.set_bounds(Rect::new(
                0.0,
                0.0,
                f64::from(size.width),
                f64::from(size.height),
            ));
            root.set_transform(Affine::scale(scale));

            let tree = ui.a11y_nodes(cursor);
            let aliases = self.names.reconcile(&tree);
            root.set_children(
                tree.root()
                    .iter()
                    .map(|node| NodeId::from(node.id().clone()))
                    .collect::<Vec<_>>(),
            );
            let mut nodes: Vec<(NodeId, Node)> = tree.into();
            // Some toolkit buttons still advertise Click when disabled.
            // AT-SPI derives the available actions directly from this list.
            for (_, node) in &mut nodes {
                if node.is_disabled() {
                    node.remove_action(Action::Click);
                }
            }
            let mut layout = LayoutState::default();
            ui.operate(renderer, &mut layout);
            layout.position_children(&mut nodes);
            let mut focus = layout
                .focus
                .filter(|id| nodes.iter().any(|(other, _)| id == other))
                .unwrap_or(self.root);
            nodes.push((self.root, root));
            remap(&mut nodes, &mut focus, &aliases);

            TreeUpdate {
                tree_id: TreeId::ROOT,
                tree: Some(Tree::new(self.root)),
                nodes,
                focus,
            }
        });
    }
}

fn widget_id(id: &core::widget::Id) -> Option<NodeId> {
    match id.0 {
        core::id::Internal::Custom(n, _) | core::id::Internal::Unique(n) => {
            Some(NodeId(n))
        }
        core::id::Internal::Set(_) => None,
    }
}

#[derive(Default)]
struct LayoutState {
    focus: Option<NodeId>,
    scroll: FxHashMap<NodeId, core::Vector>,
}

impl Operation for LayoutState {
    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
        visit(self);
    }

    fn focusable(
        &mut self,
        id: Option<&core::widget::Id>,
        _: core::Rectangle,
        state: &mut dyn operation::Focusable,
    ) {
        if state.is_focused() {
            self.focus = id.and_then(widget_id);
        }
    }

    fn scrollable(
        &mut self,
        id: Option<&core::widget::Id>,
        _: core::Rectangle,
        _: core::Rectangle,
        translation: core::Vector,
        _: &mut dyn operation::Scrollable,
    ) {
        if translation != core::Vector::ZERO
            && let Some(id) = id.and_then(widget_id)
        {
            let _ = self.scroll.insert(id, translation);
        }
    }
}

impl LayoutState {
    // Iced reports unscrolled bounds. Apply the content offset once per
    // scroll view. Nested transforms compose, the scrollbars stay fixed.
    fn position_children(&self, nodes: &mut [(NodeId, Node)]) {
        if self.scroll.is_empty() {
            return;
        }
        let mut translations = FxHashMap::default();
        for (id, node) in nodes.iter() {
            if node.role() == Role::ScrollView
                && let Some(v) = self.scroll.get(id)
            {
                let offset =
                    Affine::translate((-f64::from(v.x), -f64::from(v.y)));
                translations
                    .extend(node.children().iter().map(|id| (*id, offset)));
            }
        }
        for (id, node) in nodes {
            if node.role() != Role::ScrollBar
                && let Some(offset) = translations.get(id)
            {
                let original =
                    node.transform().copied().unwrap_or(Affine::IDENTITY);
                node.set_transform(*offset * original);
            }
        }
    }
}

/// The pinned COSMIC button handles an Event::A11y click even if the ID
/// belongs to a different button. Use the focusable widget's own keyboard
/// path, only after verifying the live target. Never broadcast that click.
pub(crate) fn handle_action<M, T, R: core::Renderer>(
    adapter: &WindowAdapter,
    request: &mut ActionRequest,
    ui: &mut UserInterface<'_, M, T, R>,
    renderer: &mut R,
    clipboard: &mut dyn core::Clipboard,
    messages: &mut Vec<M>,
) -> bool {
    if request.target_tree != TreeId::ROOT {
        return false;
    }
    let tree = ui.a11y_nodes(mouse::Cursor::Unavailable);
    let Some(node) = tree
        .root()
        .iter()
        .chain(tree.children())
        .find(|node| adapter.names.published(node) == request.target_node)
    else {
        return false;
    };
    request.target_node = NodeId::from(node.id().clone());
    let node = node.node();
    if (node.is_disabled() && request.action != Action::Focus)
        || node.is_hidden()
        || !node.supports_action(request.action)
    {
        return false;
    }
    let key = match (request.action, node.role()) {
        (Action::Focus, _) => None,
        (
            Action::Click,
            Role::Button | Role::Switch | Role::CheckBox | Role::ComboBox,
        ) => Some((key::Named::Enter, key::Code::Enter)),
        (Action::Increment, Role::Slider) => {
            Some((key::Named::ArrowUp, key::Code::ArrowUp))
        }
        (Action::Decrement, Role::Slider) => {
            Some((key::Named::ArrowDown, key::Code::ArrowDown))
        }
        _ => return false,
    };
    let id = core::id::Id::from(request.target_node.0);
    ui.operate(renderer, &mut operation::focusable::focus(id));
    let mut layout = LayoutState::default();
    ui.operate(renderer, &mut layout);
    if layout.focus != Some(request.target_node) {
        return false;
    }
    let Some((key, code)) = key else {
        return true;
    };
    let key = Key::Named(key);
    let physical_key = key::Physical::Code(code);
    let events = [
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key.clone(),
            physical_key,
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::empty(),
            text: None,
            repeat: false,
        }),
        Event::Keyboard(keyboard::Event::KeyReleased {
            key: key.clone(),
            modified_key: key,
            physical_key,
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::empty(),
        }),
    ];
    let _ = ui.update(
        &events,
        mouse::Cursor::Unavailable,
        renderer,
        clipboard,
        messages,
    );
    true
}
