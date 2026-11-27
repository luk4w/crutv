//! Textos da tela em cada idioma. Segue o idioma do sistema; sem tradução, usa inglês

pub struct Text {
    pub apps: &'static str,
    pub other_apps: &'static str,
    pub voice: &'static str,
    pub search: &'static str,
    pub inputs: &'static str,
    pub settings: &'static str,
    pub open: &'static str,
    pub app_info: &'static str,
    pub uninstall: &'static str,
}

const PT: Text = Text {
    apps: "Aplicativos",
    other_apps: "Outros aplicativos",
    voice: "Pesquisa por voz",
    search: "Pesquisar",
    inputs: "Entradas",
    settings: "Configurações",
    open: "Abrir",
    app_info: "Informações do app",
    uninstall: "Desinstalar",
};

const EN: Text = Text {
    apps: "Apps",
    other_apps: "Other apps",
    voice: "Voice search",
    search: "Search",
    inputs: "Inputs",
    settings: "Settings",
    open: "Open",
    app_info: "App info",
    uninstall: "Uninstall",
};

const ES: Text = Text {
    apps: "Aplicaciones",
    other_apps: "Otras aplicaciones",
    voice: "Búsqueda por voz",
    search: "Buscar",
    inputs: "Entradas",
    settings: "Configuración",
    open: "Abrir",
    app_info: "Información de la app",
    uninstall: "Desinstalar",
};

pub fn for_lang(lang: &str) -> &'static Text {
    match lang {
        "pt" => &PT,
        "es" => &ES,
        _ => &EN,
    }
}
