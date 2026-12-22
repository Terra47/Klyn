//! GPU NVIDIA via NVML (`libnvidia-ml.so`), a biblioteca em modo usuário que já vem com o
//! driver proprietário da NVIDIA. Substitui o antigo caminho de chamar o binário `nvidia-smi`:
//! mesma fonte de dados, sem depender de um programa externo estar no PATH.
//!
//! Simétrico ao que o Klyn já faz no Windows com `nvml.dll` (`klyn-platform-windows/src/temperature.rs`).

use std::ffi::{c_char, c_int, c_uint, c_void, CStr, CString};
use std::ptr;

#[repr(C)]
struct NvmlUtilization {
    gpu: c_uint,
    memory: c_uint,
}

#[repr(C)]
struct NvmlMemory {
    total: u64,
    free: u64,
    used: u64,
}

type NvmlInit = unsafe extern "C" fn() -> c_int;
type NvmlShutdown = unsafe extern "C" fn() -> c_int;
type NvmlCount = unsafe extern "C" fn(*mut c_uint) -> c_int;
type NvmlHandle = unsafe extern "C" fn(c_uint, *mut *mut c_void) -> c_int;
type NvmlName = unsafe extern "C" fn(*mut c_void, *mut c_char, c_uint) -> c_int;
type NvmlTemp = unsafe extern "C" fn(*mut c_void, c_uint, *mut c_uint) -> c_int;
type NvmlUtil = unsafe extern "C" fn(*mut c_void, *mut NvmlUtilization) -> c_int;
type NvmlMem = unsafe extern "C" fn(*mut c_void, *mut NvmlMemory) -> c_int;

/// Uma GPU NVIDIA lida via NVML. Cada campo é `None` quando a chamada específica falhou, sem
/// descartar o resto do que a GPU respondeu.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NvmlDevice {
    pub name: String,
    pub celsius: Option<f64>,
    pub utilization_percent: Option<f64>,
    pub memory_used_bytes: Option<u64>,
}

struct Lib(*mut c_void);
impl Drop for Lib {
    fn drop(&mut self) {
        // SAFETY: `self.0` veio de `dlopen` e só é fechado aqui, uma única vez.
        unsafe {
            libc::dlclose(self.0);
        }
    }
}

fn open_nvml() -> Option<Lib> {
    for name in ["libnvidia-ml.so.1", "libnvidia-ml.so"] {
        let cname = CString::new(name).ok()?;
        // SAFETY: `cname` é uma string C válida terminada em zero; `RTLD_NOW` resolve os
        // símbolos na hora, então uma biblioteca incompleta já falha aqui em vez de crashar
        // depois num `dlsym`.
        let handle = unsafe { libc::dlopen(cname.as_ptr(), libc::RTLD_NOW) };
        if !handle.is_null() {
            return Some(Lib(handle));
        }
    }
    None
}

/// SAFETY do chamador: `sym` deve ser o nome de uma função NVML real e `T` deve corresponder
/// exatamente à assinatura dela (conferida com `nvml.h`).
unsafe fn sym<T: Copy>(lib: &Lib, name: &str) -> Option<T> {
    let cname = CString::new(name).ok()?;
    // SAFETY: `cname` é uma string C válida; `lib.0` é um handle aberto por `open_nvml`.
    let ptr = unsafe { libc::dlsym(lib.0, cname.as_ptr()) };
    if ptr.is_null() {
        return None;
    }
    // SAFETY: repassada pelo chamador; `*mut c_void` e `T` (um `fn` C) têm o mesmo tamanho.
    Some(unsafe { std::mem::transmute_copy::<*mut c_void, T>(&ptr) })
}

/// Lê todas as GPUs NVIDIA disponíveis (temperatura, uso e memória usada) numa única sessão
/// NVML. `None` quando a biblioteca não existe nesta máquina (sem GPU NVIDIA ou driver
/// proprietário não instalado) — não é erro, é "indisponível".
pub fn nvml_devices() -> Option<Vec<NvmlDevice>> {
    let lib = open_nvml()?;
    // SAFETY: cada ponteiro de símbolo é resolvido por `dlsym` e a assinatura informada aqui
    // segue a documentação oficial da NVML (nvml.h).
    let init: NvmlInit = unsafe { sym(&lib, "nvmlInit_v2") }?;
    let shutdown: NvmlShutdown = unsafe { sym(&lib, "nvmlShutdown") }?;
    let count: NvmlCount = unsafe { sym(&lib, "nvmlDeviceGetCount_v2") }?;
    let handle: NvmlHandle = unsafe { sym(&lib, "nvmlDeviceGetHandleByIndex_v2") }?;
    let name_fn: NvmlName = unsafe { sym(&lib, "nvmlDeviceGetName") }?;
    let temp_fn: NvmlTemp = unsafe { sym(&lib, "nvmlDeviceGetTemperature") }?;
    let util_fn: Option<NvmlUtil> = unsafe { sym(&lib, "nvmlDeviceGetUtilizationRates") };
    let mem_fn: Option<NvmlMem> = unsafe { sym(&lib, "nvmlDeviceGetMemoryInfo") };

    // SAFETY: `init`/`shutdown` são pareados dentro desta função; nenhum ponteiro da NVML
    // escapa dela.
    if unsafe { init() } != 0 {
        return None;
    }
    let mut out = Vec::new();
    let mut n: c_uint = 0;
    // SAFETY: `n` é uma saída local válida.
    if unsafe { count(&mut n) } == 0 {
        for i in 0..n.min(8) {
            let mut h: *mut c_void = ptr::null_mut();
            // SAFETY: `h` é uma saída local válida.
            if unsafe { handle(i, &mut h) } != 0 || h.is_null() {
                continue;
            }
            let mut buf = [0u8; 96];
            // SAFETY: `h` veio de `handle` acima; `buf` tem o tamanho informado.
            let name = if unsafe { name_fn(h, buf.as_mut_ptr().cast(), buf.len() as c_uint) } == 0 {
                // SAFETY: a NVML terminou a string em zero dentro do buffer.
                let cstr = unsafe { CStr::from_ptr(buf.as_ptr().cast()) };
                cstr.to_string_lossy().into_owned()
            } else {
                "NVIDIA GPU".into()
            };
            let mut t: c_uint = 0;
            // SAFETY: `t` é saída local válida; 0 = NVML_TEMPERATURE_GPU.
            let celsius = (unsafe { temp_fn(h, 0, &mut t) } == 0).then(|| f64::from(t));
            let utilization_percent = util_fn.and_then(|f| {
                let mut u = NvmlUtilization { gpu: 0, memory: 0 };
                // SAFETY: `u` é saída local válida.
                (unsafe { f(h, &mut u) } == 0).then(|| f64::from(u.gpu).clamp(0.0, 100.0))
            });
            let memory_used_bytes = mem_fn.and_then(|f| {
                let mut m = NvmlMemory {
                    total: 0,
                    free: 0,
                    used: 0,
                };
                // SAFETY: `m` é saída local válida.
                (unsafe { f(h, &mut m) } == 0).then_some(m.used)
            });
            out.push(NvmlDevice {
                name,
                celsius,
                utilization_percent,
                memory_used_bytes,
            });
        }
    }
    // SAFETY: pareado com o `init` acima.
    unsafe {
        shutdown();
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_devices_never_panics() {
        // Com ou sem `libnvidia-ml.so` na máquina (normalmente ausente em CI), a função só
        // deve devolver `None`/`Some`, nunca entrar em pânico.
        let _ = nvml_devices();
    }
}
