/// Activity do Android: (pacote, classe)
pub type Component = (String, String);

pub enum Kind {
    Activity,
    /// Ações de Intent; abre a primeira que tiver quem atenda
    Actions(&'static [&'static str]),
}

pub struct App {
    pub label: String,
    pub package: String,
    pub class: String,
    pub kind: Kind,
    /// App de TV (LEANBACK_LAUNCHER); os outros vão pra "Outros apps"
    pub tv: bool,
    pub banner: Option<Vec<u32>>,
    pub system: bool,
}

impl App {
    pub fn shortcut(actions: &'static [&'static str]) -> App {
        App {
            label: String::new(),
            package: String::new(),
            class: String::new(),
            kind: Kind::Actions(actions),
            tv: true,
            banner: None,
            system: true,
        }
    }

    pub fn is(&self, (package, class): &Component) -> bool {
        &self.package == package && &self.class == class
    }
}

pub struct Input {
    pub id: String,
    pub label: String,
}
