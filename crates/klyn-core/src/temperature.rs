//! Temperatura de CPU e GPU a partir de várias fontes, da mais segura à menos. Este módulo é puro:
//! recebe leituras brutas (`RawSensor`) já coletadas pelos adaptadores e decide qual vale.
//!
//! Regras: leitura fora do plausível (≤ 0 °C ou > 125 °C) é descartada, nunca arredondada para
//! parecer boa; o valor mostrado sempre diz de qual fonte veio; e uma estimativa de zona térmica
//! do ACPI só serve como último recurso e vem marcada como aproximada.

/// De onde veio a leitura, em ordem de confiança para cada alvo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SensorSource {
    /// Biblioteca de gerenciamento do driver NVIDIA (nvml.dll).
    Nvml,
    /// Memória compartilhada do HWiNFO, se ele estiver aberto com sensores.
    HwInfo,
    /// MSI Afterburner (memória compartilhada do monitoramento), se estiver aberto.
    MsiAfterburner,
    /// Core Temp (memória compartilhada do SDK oficial), se estiver aberto.
    CoreTemp,
    /// LibreHardwareMonitor (WMI), se estiver aberto.
    LibreHardwareMonitor,
    /// OpenHardwareMonitor (WMI), se estiver aberto.
    OpenHardwareMonitor,
    /// Zona térmica do ACPI exposta pelo Windows (aproximada, nem sempre é o processador).
    AcpiThermalZone,
    /// Sensores do kernel Linux (`/sys/class/hwmon`), lidos em modo usuário.
    Hwmon,
}

impl SensorSource {
    pub fn code(self) -> &'static str {
        match self {
            SensorSource::Nvml => "nvml",
            SensorSource::HwInfo => "hwinfo",
            SensorSource::MsiAfterburner => "msiAfterburner",
            SensorSource::CoreTemp => "coreTemp",
            SensorSource::LibreHardwareMonitor => "libreHardwareMonitor",
            SensorSource::OpenHardwareMonitor => "openHardwareMonitor",
            SensorSource::AcpiThermalZone => "acpi",
            SensorSource::Hwmon => "hwmon",
        }
    }
}

/// Leitura bruta de um sensor de temperatura.
#[derive(Debug, Clone, PartialEq)]
pub struct RawSensor {
    pub source: SensorSource,
    /// Nome do sensor como a fonte informa (ex.: "CPU Package", "GPU Temperature").
    pub label: String,
    /// Dispositivo dono do sensor, quando a fonte informa (ex.: "/intelcpu/0", "NVIDIA GeForce...").
    pub parent: String,
    pub celsius: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempReading {
    pub celsius: f64,
    pub source: SensorSource,
    pub label: String,
    /// Verdadeiro quando não é a temperatura do próprio chip (zona térmica do ACPI).
    pub approximate: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Normal,
    Warm,
    Hot,
}

impl SensorSource {
    /// Fontes de leitura rápida (driver da placa ou memória compartilhada de outro programa).
    /// As outras passam pelo WMI, que leva centenas de milissegundos.
    pub fn is_fast(self) -> bool {
        matches!(
            self,
            SensorSource::Nvml
                | SensorSource::HwInfo
                | SensorSource::MsiAfterburner
                | SensorSource::CoreTemp
                | SensorSource::Hwmon
        )
    }
}

/// Faixa de leituras plausíveis para um sensor de CPU ou GPU.
pub fn plausible(c: f64) -> bool {
    c.is_finite() && c > 0.0 && c <= 125.0
}

/// A zona térmica genérica do Windows costuma travar em valores irreais (ex.: 20 °C ou menos em
/// PC de mesa). Abaixo disto ela não é confiável, então a leitura é descartada, não exibida.
pub const ACPI_MIN_TRUSTED_C: f64 = 25.0;

fn trusted(s: &RawSensor) -> bool {
    plausible(s.celsius)
        && (s.source != SensorSource::AcpiThermalZone || s.celsius >= ACPI_MIN_TRUSTED_C)
}

/// Níveis para o aviso discreto: ≥ 80 °C "quente", ≥ 90 °C "muito quente". Valem para CPU e GPU
/// como regra geral; cada fabricante tem o seu limite, por isso o texto fala em "alta", não em dano.
pub fn level(c: f64) -> Level {
    if c >= 90.0 {
        Level::Hot
    } else if c >= 80.0 {
        Level::Warm
    } else {
        Level::Normal
    }
}

fn lower(s: &str) -> String {
    s.to_lowercase()
}

fn is_gpu_sensor(s: &RawSensor) -> bool {
    let (l, p) = (lower(&s.label), lower(&s.parent));
    p.contains("gpu") || p.contains("nvidia") || p.contains("radeon") || l.contains("gpu")
}

fn is_cpu_sensor(s: &RawSensor) -> bool {
    if is_gpu_sensor(s) {
        return false;
    }
    let (l, p) = (lower(&s.label), lower(&s.parent));
    p.contains("cpu") || l.contains("cpu") || l.contains("tctl") || l.contains("tdie")
}

/// Pontuação do nome do sensor de CPU: pacote/die valem mais que um núcleo isolado.
fn cpu_label_rank(label: &str) -> u8 {
    let l = lower(label);
    if l.contains("package") || l.contains("tctl") || l.contains("tdie") || l.contains("cpu die") {
        3
    } else if l == "cpu"
        || l.contains("cpu (")
        || l.contains("core average")
        || l.contains("average")
    {
        2
    } else if l.contains("core") {
        1
    } else {
        0
    }
}

fn gpu_label_rank(label: &str) -> u8 {
    let l = lower(label);
    if l.contains("hot spot")
        || l.contains("hotspot")
        || l.contains("junction")
        || l.contains("memory")
    {
        0
    } else if l.contains("gpu temperature") || l.contains("gpu core") || l == "gpu" {
        2
    } else {
        1
    }
}

/// Ordem de confiança por fonte para cada alvo (menor = melhor).
fn cpu_source_rank(s: SensorSource) -> u8 {
    match s {
        // Memória compartilhada (leitura em microssegundos) vem antes do WMI (centenas de ms).
        SensorSource::HwInfo => 0,
        SensorSource::MsiAfterburner => 1,
        SensorSource::CoreTemp => 2,
        SensorSource::LibreHardwareMonitor => 3,
        SensorSource::OpenHardwareMonitor => 4,
        SensorSource::AcpiThermalZone => 5,
        SensorSource::Nvml => 9,
        SensorSource::Hwmon => 0,
    }
}

fn gpu_source_rank(s: SensorSource) -> u8 {
    match s {
        SensorSource::Nvml => 0,
        SensorSource::MsiAfterburner => 1,
        SensorSource::HwInfo => 2,
        SensorSource::LibreHardwareMonitor => 3,
        SensorSource::OpenHardwareMonitor => 4,
        SensorSource::CoreTemp => 9,
        SensorSource::AcpiThermalZone => 9,
        SensorSource::Hwmon => 1,
    }
}

fn reading(s: &RawSensor) -> TempReading {
    TempReading {
        celsius: s.celsius,
        source: s.source,
        label: s.label.clone(),
        approximate: s.source == SensorSource::AcpiThermalZone,
    }
}

/// Melhor leitura de CPU: fonte mais confiável primeiro; dentro dela, o sensor mais representativo.
pub fn pick_cpu(sensors: &[RawSensor]) -> Option<TempReading> {
    sensors
        .iter()
        .filter(|s| trusted(s))
        .filter(|s| s.source == SensorSource::AcpiThermalZone || is_cpu_sensor(s))
        .filter(|s| s.source != SensorSource::Nvml)
        .min_by(|a, b| {
            let ka = (cpu_source_rank(a.source), 3 - cpu_label_rank(&a.label));
            let kb = (cpu_source_rank(b.source), 3 - cpu_label_rank(&b.label));
            ka.cmp(&kb).then(
                b.celsius
                    .partial_cmp(&a.celsius)
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
        })
        .map(reading)
}

/// Melhor leitura de GPU. Com mais de uma GPU, vale a mais quente (a que mais importa).
pub fn pick_gpu(sensors: &[RawSensor]) -> Option<TempReading> {
    sensors
        .iter()
        .filter(|s| plausible(s.celsius))
        .filter(|s| {
            !matches!(
                s.source,
                SensorSource::AcpiThermalZone | SensorSource::CoreTemp
            ) && is_gpu_sensor(s)
        })
        .filter(|s| gpu_label_rank(&s.label) > 0)
        .min_by(|a, b| {
            let ka = (gpu_source_rank(a.source), 3 - gpu_label_rank(&a.label));
            let kb = (gpu_source_rank(b.source), 3 - gpu_label_rank(&b.label));
            ka.cmp(&kb).then(
                b.celsius
                    .partial_cmp(&a.celsius)
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
        })
        .map(reading)
}

/// Resultado de tentar uma fonte, para explicar ao usuário por que não há leitura.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttemptStatus {
    /// Respondeu com `n` sensores de temperatura.
    Read(usize),
    /// O programa ou driver não está presente ou não está aberto neste computador.
    NotAvailable,
    /// Falhou por outro motivo (acesso negado, erro do sistema...).
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attempt {
    pub source: SensorSource,
    pub status: AttemptStatus,
}

/// Tudo o que as fontes devolveram numa varredura.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scan {
    pub sensors: Vec<RawSensor>,
    pub attempts: Vec<Attempt>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Temperatures {
    pub cpu: Option<TempReading>,
    pub gpu: Option<TempReading>,
    pub attempts: Vec<Attempt>,
}

/// Decide as leituras de CPU e GPU de uma varredura.
pub fn summarize(scan: Scan) -> Temperatures {
    Temperatures {
        cpu: pick_cpu(&scan.sensors),
        gpu: pick_gpu(&scan.sensors),
        attempts: scan.attempts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(source: SensorSource, label: &str, parent: &str, celsius: f64) -> RawSensor {
        RawSensor {
            source,
            label: label.into(),
            parent: parent.into(),
            celsius,
        }
    }

    #[test]
    fn cpu_prefers_package_from_hwinfo_over_acpi() {
        let all = [
            s(SensorSource::AcpiThermalZone, "ThermalZone", "", 41.0),
            s(
                SensorSource::LibreHardwareMonitor,
                "Core #1",
                "/intelcpu/0",
                55.0,
            ),
            s(SensorSource::HwInfo, "CPU Package", "Intel Core", 61.0),
            s(SensorSource::HwInfo, "Core 0", "Intel Core", 58.0),
        ];
        let r = pick_cpu(&all).unwrap();
        assert_eq!(r.source, SensorSource::HwInfo);
        assert_eq!(r.celsius, 61.0);
        assert!(!r.approximate);
    }

    #[test]
    fn cpu_prefers_afterburner_over_wmi_monitors() {
        let all = [
            s(SensorSource::LibreHardwareMonitor, "CPU Package", "", 50.0),
            s(SensorSource::MsiAfterburner, "CPU temperature", "", 48.0),
        ];
        assert_eq!(pick_cpu(&all).unwrap().source, SensorSource::MsiAfterburner);
    }

    #[test]
    fn acpi_reading_below_25_is_dropped_as_untrustworthy() {
        let low = [s(SensorSource::AcpiThermalZone, "ThermalZone", "", 18.0)];
        assert!(pick_cpu(&low).is_none());
        let ok = [s(SensorSource::AcpiThermalZone, "ThermalZone", "", 25.0)];
        assert!(pick_cpu(&ok).is_some());
        // Outras fontes não sofrem o corte.
        let hw = [s(SensorSource::HwInfo, "CPU Package", "", 22.0)];
        assert!(pick_cpu(&hw).is_some());
    }

    #[test]
    fn acpi_is_last_resort_and_marked_approximate() {
        let all = [s(SensorSource::AcpiThermalZone, "ThermalZone", "", 47.0)];
        let r = pick_cpu(&all).unwrap();
        assert!(r.approximate);
    }

    #[test]
    fn implausible_values_are_dropped_not_clamped() {
        let all = [
            s(SensorSource::HwInfo, "CPU Package", "cpu", 0.0),
            s(SensorSource::HwInfo, "CPU (Tctl/Tdie)", "cpu", 255.0),
            s(SensorSource::HwInfo, "Core 0", "cpu", f64::NAN),
        ];
        assert!(pick_cpu(&all).is_none());
    }

    #[test]
    fn gpu_sensor_never_counts_as_cpu_and_vice_versa() {
        let all = [
            s(
                SensorSource::HwInfo,
                "GPU Temperature",
                "NVIDIA GeForce",
                66.0,
            ),
            s(SensorSource::HwInfo, "CPU Package", "Intel Core", 50.0),
        ];
        assert_eq!(pick_cpu(&all).unwrap().celsius, 50.0);
        assert_eq!(pick_gpu(&all).unwrap().celsius, 66.0);
    }

    #[test]
    fn gpu_prefers_nvml_and_skips_hotspot_and_memory_sensors() {
        let all = [
            s(
                SensorSource::HwInfo,
                "GPU Hot Spot Temperature",
                "gpu",
                90.0,
            ),
            s(SensorSource::HwInfo, "GPU Temperature", "gpu", 70.0),
            s(
                SensorSource::Nvml,
                "GPU Temperature",
                "NVIDIA GeForce RTX",
                68.0,
            ),
        ];
        let r = pick_gpu(&all).unwrap();
        assert_eq!(r.source, SensorSource::Nvml);
        assert_eq!(r.celsius, 68.0);
        let only_hot = [s(
            SensorSource::HwInfo,
            "GPU Memory Junction Temperature",
            "gpu",
            80.0,
        )];
        assert!(pick_gpu(&only_hot).is_none());
    }

    #[test]
    fn acpi_never_becomes_gpu_and_nvml_never_becomes_cpu() {
        let all = [
            s(SensorSource::AcpiThermalZone, "GPU zone", "gpu", 50.0),
            s(SensorSource::Nvml, "GPU Temperature", "cpu gpu", 50.0),
        ];
        assert!(pick_cpu(&all).is_none() || pick_cpu(&all).unwrap().source != SensorSource::Nvml);
        assert!(pick_gpu(&all).unwrap().source == SensorSource::Nvml);
    }

    #[test]
    fn levels_are_discrete_and_ordered() {
        assert_eq!(level(40.0), Level::Normal);
        assert_eq!(level(80.0), Level::Warm);
        assert_eq!(level(89.9), Level::Warm);
        assert_eq!(level(90.0), Level::Hot);
    }
}
