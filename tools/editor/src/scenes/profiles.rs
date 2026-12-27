// The editor can switch packages while the game normally binds one static pack.
use std::rc::Rc;
#[derive(Clone, Default)]
pub(crate) struct PreviewPack(Rc<HashMap<u8, Rc<Profile>>>);
thread_local! {
    static ACTIVE_PREVIEW: std::cell::RefCell<Option<PreviewPack>> = const { std::cell::RefCell::new(None) };
}
impl PreviewPack {
    pub fn read(raw: &[u8]) -> Option<Self> {
        Some(Self(Rc::new(
            decode(raw)?
                .into_iter()
                .map(|(i, e)| (i, Rc::new(e.profile)))
                .collect(),
        )))
    }
    pub fn names(&self) -> impl Iterator<Item = (u8, &str)> {
        self.0.iter().map(|(&i, p)| (i, p.name.as_str()))
    }
    pub fn render<T>(&self, f: impl FnOnce() -> T) -> T {
        struct Restore(Option<PreviewPack>);
        impl Drop for Restore {
            fn drop(&mut self) {
                ACTIVE_PREVIEW.replace(self.0.take());
            }
        }
        let _restore = Restore(ACTIVE_PREVIEW.replace(Some(self.clone())));
        f()
    }
}
pub enum ProfileRef {
    Builtin(&'static Profile),
    Preview(Rc<Profile>),
}
impl std::ops::Deref for ProfileRef {
    type Target = Profile;
    fn deref(&self) -> &Profile {
        match self {
            Self::Builtin(p) => p,
            Self::Preview(p) => p,
        }
    }
}
impl Venue {
    pub fn profile(self) -> Option<ProfileRef> {
        let key = if self.arena().is_some() {
            200 + self.competition as u8
        } else {
            self.club?
        };
        ACTIVE_PREVIEW.with_borrow(|active| match active {
            Some(set) => set.0.get(&key).cloned().map(ProfileRef::Preview),
            None => Some(ProfileRef::Builtin(&pack().get(&key)?.profile)),
        })
    }
}
