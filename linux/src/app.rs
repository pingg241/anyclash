//! One shared state and a list of watchers. A widget that shows part of
//! the state registers a watcher once; every change re-runs the
//! watchers, so the sidebar, the overview and a group page never disagree.

use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use crate::model::State;

type Watcher = Box<dyn Fn(&State)>;
type Navigator = Box<dyn Fn(&str)>;

pub struct Ctx {
    state: RefCell<State>,
    watchers: RefCell<Vec<Watcher>>,
    navigate: OnceCell<Navigator>,
    toast: OnceCell<adw::ToastOverlay>,
    window: OnceCell<adw::ApplicationWindow>,
}

pub type App = Rc<Ctx>;

impl Ctx {
    pub fn new(state: State) -> App {
        Rc::new(Self {
            state: RefCell::new(state),
            watchers: RefCell::default(),
            navigate: OnceCell::new(),
            toast: OnceCell::new(),
            window: OnceCell::new(),
        })
    }

    pub fn read<T>(&self, f: impl FnOnce(&State) -> T) -> T {
        f(&self.state.borrow())
    }

    /// Runs `f` now and after every change.
    pub fn watch(&self, f: impl Fn(&State) + 'static) {
        f(&self.state.borrow());
        self.watchers.borrow_mut().push(Box::new(f));
    }

    pub fn update(&self, f: impl FnOnce(&mut State)) {
        f(&mut self.state.borrow_mut());
        let state = self.state.borrow();
        for w in self.watchers.borrow().iter() {
            w(&state);
        }
    }

    pub fn set_navigator(&self, f: impl Fn(&str) + 'static) {
        let _ = self.navigate.set(Box::new(f));
    }

    /// Opens a page by tag: `overview`, `rules`, `group:节点选择` …
    pub fn go(&self, tag: &str) {
        if let Some(f) = self.navigate.get() {
            f(tag);
        }
    }

    pub fn set_window(&self, window: &adw::ApplicationWindow, toast: &adw::ToastOverlay) {
        let _ = self.window.set(window.clone());
        let _ = self.toast.set(toast.clone());
    }

    pub fn window(&self) -> &adw::ApplicationWindow {
        self.window.get().expect("window is set before pages need it")
    }

    pub fn toast(&self, text: &str) {
        if let Some(t) = self.toast.get() {
            let toast = adw::Toast::new(text);
            toast.set_timeout(2);
            t.add_toast(toast);
        }
    }
}
