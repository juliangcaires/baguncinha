// Sem isto, o app abriria uma janela de terminal junto.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Ponte entre a interface e o motor. Cada `#[tauri::command]` é como uma action de um
//! controller: recebe parâmetros do React (`invoke`), chama o motor e devolve JSON.

mod analise;
mod estado;
mod limpar;
mod relatorio;
mod sistema;

use tauri::Manager;

fn main() {
    if std::env::args().any(|arg| arg == sistema::AGUARDAR) {
        std::thread::sleep(std::time::Duration::from_millis(1500));
    }
    tauri::Builder::default()
        // Dois apps abertos poderiam limpar o mesmo item ao mesmo tempo.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(janela) = app.get_webview_window("main") {
                let _ = janela.unminimize();
                let _ = janela.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .manage(estado::Estado::default())
        .invoke_handler(tauri::generate_handler![
            analise::iniciar_scan,
            analise::pausar_scan,
            analise::cancelar_scan,
            analise::abrir_lista,
            analise::ler_linhas,
            analise::posicao_na_lista,
            analise::detalhes,
            analise::resumo,
            analise::mapa,
            analise::pastas_sem_acesso,
            analise::procurar_duplicados,
            analise::cancelar_duplicados,
            analise::grupos_duplicados,
            limpar::marcar,
            limpar::marcar_intervalo,
            limpar::marcar_tudo,
            limpar::desmarcar_tudo,
            limpar::marcar_lixo,
            limpar::marcar_copias,
            limpar::manter_mais_antigas,
            limpar::liberar_protegido,
            limpar::revisar,
            limpar::versionados,
            limpar::limpar,
            limpar::desfazer,
            relatorio::relatorio,
            relatorio::desinstalar,
            sistema::pasta_inicial,
            sistema::discos,
            sistema::escolher_pasta,
            sistema::abrir_pasta,
            sistema::reproduzir,
            sistema::abrir_lixeira,
            sistema::abrir_limpeza_de_disco,
            sistema::reabrir_como_administrador,
        ])
        .run(tauri::generate_context!())
        .expect("não foi possível abrir o Baguncinha");
}
