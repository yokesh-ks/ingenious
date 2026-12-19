//! This computer's RAM and GPU memory, and whether a local model should
//! fit in it (PRD 2.0 §14, #560). Reading the numbers is left to the host;
//! this module reads the probes' text and does the sums.

use api_types::{GpuMemory, LocalModelFit, MemoryAmount};

const KIB: u64 = 1024;
const MIB: u64 = 1024 * KIB;

/// Room a run needs beyond the model file: its context cache and the
/// runtime itself. A rough allowance, as Ollama's own estimates are.
const OVERHEAD: u64 = 512 * MIB;

/// Linux's `/proc/meminfo`.
pub fn parse_meminfo(text: &str) -> Option<MemoryAmount> {
    let field = |name: &str| -> Option<u64> {
        text.lines().find_map(|line| {
            let rest = line.strip_prefix(name)?.strip_prefix(':')?;
            let kib: u64 = rest.trim().trim_end_matches("kB").trim().parse().ok()?;
            Some(kib * KIB)
        })
    };
    let total = field("MemTotal")?;
    let available = field("MemAvailable").or_else(|| field("MemFree"))?;
    Some(MemoryAmount { total, available })
}

/// macOS: `sysctl -n hw.memsize` for the total and `vm_stat` for what is
/// free; free, inactive and purgeable pages can all be given to a new
/// process.
pub fn parse_mac(memsize: &str, vm_stat: &str) -> Option<MemoryAmount> {
    let total: u64 = memsize.trim().parse().ok()?;
    let page: u64 = vm_stat
        .lines()
        .next()
        .and_then(|line| line.split("page size of").nth(1))
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|n| n.parse().ok())
        .unwrap_or(4096);
    let pages = |name: &str| -> u64 {
        vm_stat
            .lines()
            .find_map(|line| {
                let rest = line.strip_prefix(name)?.strip_prefix(':')?;
                rest.trim().trim_end_matches('.').parse::<u64>().ok()
            })
            .unwrap_or(0)
    };
    let free = pages("Pages free") + pages("Pages inactive") + pages("Pages purgeable");
    Some(MemoryAmount {
        total,
        available: (free * page).min(total),
    })
}

/// Windows: `TotalVisibleMemorySize` and `FreePhysicalMemory`, in KiB, one
/// a line, as PowerShell prints them.
pub fn parse_windows(text: &str) -> Option<MemoryAmount> {
    let mut numbers = text
        .lines()
        .filter_map(|line| line.trim().parse::<u64>().ok());
    let total = numbers.next()? * KIB;
    let available = numbers.next()? * KIB;
    Some(MemoryAmount { total, available })
}

/// `nvidia-smi --query-gpu=name,memory.total,memory.used
/// --format=csv,noheader,nounits`: one GPU a line, sizes in MiB.
pub fn parse_nvidia_smi(text: &str) -> Vec<GpuMemory> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.rsplitn(3, ',').map(str::trim);
            let used: u64 = parts.next()?.parse().ok()?;
            let total: u64 = parts.next()?.parse().ok()?;
            let name = parts.next()?.to_string();
            Some(GpuMemory {
                name,
                memory: MemoryAmount {
                    total: total * MIB,
                    available: total.saturating_sub(used) * MIB,
                },
                shared: false,
            })
        })
        .collect()
}

/// About how many bytes a run of a model whose file is `size` bytes needs.
pub fn needs(size: u64) -> u64 {
    size + size / 5 + OVERHEAD
}

/// Bytes a new model can use: free RAM and free memory on GPUs of their
/// own, since a runtime splits a model between them.
pub fn free(ram: Option<MemoryAmount>, gpus: &[GpuMemory]) -> Option<u64> {
    let own_gpus: u64 = gpus
        .iter()
        .filter(|gpu| !gpu.shared)
        .map(|gpu| gpu.memory.available)
        .sum();
    ram.map(|ram| ram.available + own_gpus)
}

/// Each model's fit. A loaded model fits, being in memory already; with
/// memory unknown, every model is taken to fit, since there is nothing to
/// warn from.
pub fn fits(
    models: &[(String, u64)],
    loaded: &[String],
    ram: Option<MemoryAmount>,
    gpus: &[GpuMemory],
) -> Vec<LocalModelFit> {
    let room = free(ram, gpus);
    models
        .iter()
        .map(|(model, size)| {
            let needs = needs(*size);
            let loaded = loaded.iter().any(|name| name == model);
            LocalModelFit {
                model: model.clone(),
                size: *size,
                needs,
                loaded,
                fits: loaded || room.is_none_or(|room| needs <= room),
            }
        })
        .collect()
}

/// A size in GB to one decimal place, for the inbox's English titles.
pub fn gigabytes(bytes: u64) -> String {
    let tenths = (bytes as f64 / 1e9 * 10.0).round() / 10.0;
    format!("{tenths:.1} GB")
}

/// The inbox title that warns `fit` may not fit.
pub fn warning(fit: &LocalModelFit, free: u64) -> String {
    format!(
        "{} may not fit in memory: a run needs about {} and about {} is free",
        fit.model,
        gigabytes(fit.needs),
        gigabytes(free)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1024 * MIB;

    #[test]
    fn linux_memory_counts_what_a_process_can_have() {
        let text = "MemTotal:       16303428 kB\nMemFree:          800000 kB\nMemAvailable:    8151714 kB\n";
        let ram = parse_meminfo(text).unwrap();
        assert_eq!(ram.total, 16_303_428 * KIB);
        assert_eq!(ram.available, 8_151_714 * KIB);
        assert!(parse_meminfo("nothing here").is_none());
    }

    #[test]
    fn mac_memory_adds_free_inactive_and_purgeable_pages() {
        let vm = "Mach Virtual Memory Statistics: (page size of 16384 bytes)\nPages free:                               10000.\nPages active:                             50000.\nPages inactive:                           20000.\nPages purgeable:                           1000.\n";
        let ram = parse_mac("17179869184\n", vm).unwrap();
        assert_eq!(ram.total, 16 * GIB);
        assert_eq!(ram.available, 31_000 * 16_384);
    }

    #[test]
    fn windows_memory_reads_two_numbers_in_kib() {
        let ram = parse_windows("16677428\r\n7340032\r\n").unwrap();
        assert_eq!(ram.total, 16_677_428 * KIB);
        assert_eq!(ram.available, 7_340_032 * KIB);
    }

    #[test]
    fn nvidia_gpus_are_read_one_a_line_even_with_commas_in_names() {
        let gpus =
            parse_nvidia_smi("NVIDIA GeForce RTX 4090, 24564, 1024\nTesla, T4, 15360, 15360\n");
        assert_eq!(gpus.len(), 2);
        assert_eq!(gpus[0].name, "NVIDIA GeForce RTX 4090");
        assert_eq!(gpus[0].memory.available, 23_540 * MIB);
        assert_eq!(gpus[1].name, "Tesla, T4");
        assert_eq!(gpus[1].memory.available, 0);
        assert!(parse_nvidia_smi("").is_empty());
    }

    #[test]
    fn a_model_bigger_than_free_memory_does_not_fit_unless_it_is_loaded() {
        let ram = Some(MemoryAmount {
            total: 16 * GIB,
            available: 8 * GIB,
        });
        let gpu = GpuMemory {
            name: "gpu".into(),
            memory: MemoryAmount {
                total: 8 * GIB,
                available: 6 * GIB,
            },
            shared: false,
        };
        let models = vec![
            ("small".to_string(), 4 * GIB),
            ("big".to_string(), 40 * GIB),
            ("held".to_string(), 40 * GIB),
        ];
        let fits = fits(
            &models,
            &["held".to_string()],
            ram,
            std::slice::from_ref(&gpu),
        );
        assert!(fits[0].fits);
        assert!(!fits[1].fits);
        assert!(fits[2].fits && fits[2].loaded);
        // Without a GPU only RAM counts; a shared GPU adds nothing.
        let shared = GpuMemory {
            shared: true,
            ..gpu
        };
        assert_eq!(free(ram, &[shared]), Some(8 * GIB));
        // With memory unknown nothing is flagged.
        assert!(super::fits(&models, &[], None, &[])[1].fits);
        assert!(warning(&fits[1], 14 * GIB).starts_with("big may not fit"));
    }
}
