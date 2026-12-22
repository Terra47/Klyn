//! FPS medido pelo próprio Klyn, sem depender do RTSS: lê os eventos de "Present" que o DXGI do
//! Windows já expõe via ETW (o mesmo mecanismo que o PresentMon usa por baixo dos panos). Isso é
//! um recurso do sistema operacional: nenhum driver é carregado, nenhuma DLL é injetada em outro
//! processo e nenhuma memória de outro processo é lida. Ver a pesquisa em
//! `klyn/pesquisa/overlay-e-melhorias.md` (seção 1.3) para as fontes.
//!
//! Abrir a captura exige a sessão ser administrador ou estar no grupo "Performance Log Users";
//! sem isso, `start` devolve um erro claro e quem chama mostra "indisponível", nunca uma
//! estimativa.
//!
//! Provedor `Microsoft-Windows-DXGI` (GUID fixo, documentado pela Microsoft), evento
//! `Present_Start` (id 0x2a = 42): um por troca de quadro apresentada, com o PID de quem
//! apresentou já no cabeçalho do evento.

use ferrisetw::native::EvntraceNativeError;
use ferrisetw::provider::{EventFilter, Provider};
use ferrisetw::schema_locator::SchemaLocator;
use ferrisetw::trace::{TraceError, UserTrace};
use ferrisetw::EventRecord;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const DXGI_PROVIDER: &str = "CA11C036-0102-4A2D-A6AD-F03CFED5D3C9";
const PRESENT_START_ID: u16 = 0x2a;
/// Janela usada para a FPS instantânea; menos que isso oscila demais, mais não deixa mais estável.
const WINDOW: Duration = Duration::from_secs(3);
/// Teto de quadros guardados por processo, para a captura nunca crescer sem limite.
const MAX_FRAMES: usize = 1000;
/// Acima disto a leitura não é plausível.
const MAX_FPS: f64 = 2_000.0;

type FrameMap = Arc<Mutex<HashMap<u32, VecDeque<Instant>>>>;

/// Captura em andamento. Encerra ao ser descartada.
pub struct FpsEtw {
    frames: FrameMap,
    _trace: UserTrace,
}

impl FpsEtw {
    /// Liga a captura. `Err` descreve por que não deu, já no formato para mostrar à pessoa.
    pub fn start() -> Result<Self, String> {
        let frames: FrameMap = Arc::new(Mutex::new(HashMap::new()));
        let for_callback = Arc::clone(&frames);
        let callback = move |record: &EventRecord, _: &SchemaLocator| {
            let pid = record.process_id();
            let Ok(mut map) = for_callback.lock() else {
                return;
            };
            let q = map.entry(pid).or_default();
            q.push_back(Instant::now());
            while q.len() > MAX_FRAMES {
                q.pop_front();
            }
        };
        let provider = Provider::by_guid(DXGI_PROVIDER)
            .add_filter(EventFilter::ByEventIds(vec![PRESENT_START_ID]))
            .add_callback(callback)
            .build();
        let trace = UserTrace::new()
            .named("KlynFps".to_owned())
            .enable(provider)
            .start_and_process()
            .map_err(describe_start_error)?;
        Ok(Self {
            frames,
            _trace: trace,
        })
    }

    /// FPS do processo nos últimos instantes. `None` enquanto não há quadros recentes o
    /// bastante (processo não apresenta nada pela DXGI, ou é cedo demais na captura).
    pub fn fps_for(&self, pid: u32) -> Option<f64> {
        let mut map = self.frames.lock().ok()?;
        let q = map.get_mut(&pid)?;
        let cutoff = Instant::now().checked_sub(WINDOW)?;
        while q.front().is_some_and(|t| *t < cutoff) {
            q.pop_front();
        }
        if q.len() < 2 {
            return None;
        }
        let span = q.back()?.duration_since(*q.front()?).as_secs_f64();
        if span <= 0.0 {
            return None;
        }
        let fps = (q.len() - 1) as f64 / span;
        (fps.is_finite() && fps > 0.0 && fps <= MAX_FPS).then_some(fps)
    }
}

fn describe_start_error(e: TraceError) -> String {
    if let TraceError::EtwNativeError(EvntraceNativeError::IoError(io)) = &e {
        if io.raw_os_error() == Some(5) {
            return "indisponível: exige administrador ou o grupo \"Performance Log Users\""
                .to_owned();
        }
    }
    format!("não foi possível iniciar a captura de FPS via ETW: {e:?}")
}
