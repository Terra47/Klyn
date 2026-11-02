//! Serializa o uso de COM/WinRT/WMI neste processo.
//!
//! A primeira ativação de COM no processo (e o `CoInitializeSecurity` que o crate `wmi` chama)
//! não tolera corrida com outras threads iniciando COM ao mesmo tempo: nos testes paralelos
//! isso apareceu como travamento e como access violation esporádicos. Todas as consultas
//! COM do adaptador (WMI, Agendador de Tarefas, MSIX) passam por esta trava. São consultas
//! raras e já em cache, então a serialização não pesa.

use std::sync::{Mutex, MutexGuard};

static COM_LOCK: Mutex<()> = Mutex::new(());

/// Trava de uso de COM. Envenenamento é ignorado: a trava não guarda dados.
pub(crate) fn lock() -> MutexGuard<'static, ()> {
    COM_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}
