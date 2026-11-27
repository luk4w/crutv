//! O que o launcher abriu e quando ("pacote<TAB>ms" por linha)
//! Permite ordenar por recentes mesmo sem a permissão de estatísticas de uso

use std::collections::HashMap;
use std::path::Path;

const MAX: usize = 64;

pub fn load(path: &Path) -> HashMap<String, i64> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let (pkg, t) = l.split_once('\t')?;
            Some((pkg.to_string(), t.parse().ok()?))
        })
        .collect()
}

pub fn record(path: &Path, package: &str, now_ms: i64) {
    let mut all = load(path);
    all.insert(package.to_string(), now_ms);
    let mut v: Vec<_> = all.into_iter().collect();
    v.sort_by_key(|(_, t)| std::cmp::Reverse(*t));
    v.truncate(MAX);
    let text: String = v.iter().map(|(p, t)| format!("{p}\t{t}\n")).collect();
    if let Err(e) = std::fs::write(path, text) {
        log::warn!("histórico: {e}");
    }
}
