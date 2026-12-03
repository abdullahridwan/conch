//! Pinned model list (LOCAL-AI-APP.md, "Candidate models"). Largest first.
//! Revision and SHA-256 are fixed; never float these.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelSpec {
    pub id: &'static str,
    pub repo: &'static str,
    pub revision: &'static str,
    pub file: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
    /// MiB needed at a 4096 and an 8192 context, from `llama-fit-params -fitp on`
    /// (llama.cpp v1.1.0, all layers on Metal): device plus host. Re-measure when
    /// the engine, the file or the context changes.
    pub need_mib: (u64, u64),
}

pub const MODELS: [ModelSpec; 3] = [
    ModelSpec {
        id: "large",
        repo: "unsloth/Qwen3.5-4B-GGUF",
        revision: "e87f176479d0855a907a41277aca2f8ee7a09523",
        file: "Qwen3.5-4B-Q4_K_M.gguf",
        bytes: 2_740_937_888,
        sha256: "00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4",
        need_mib: (3835, 3975),
    },
    ModelSpec {
        id: "medium",
        repo: "unsloth/Qwen3.5-2B-GGUF",
        revision: "f6d5376be1edb4d416d56da11e5397a961aca8ae",
        file: "Qwen3.5-2B-Q4_K_M.gguf",
        bytes: 1_280_835_840,
        sha256: "aaf42c8b7c3cab2bf3d69c355048d4a0ee9973d48f16c731c0520ee914699223",
        need_mib: (2220, 2280),
    },
    ModelSpec {
        id: "small",
        repo: "unsloth/Qwen3.5-0.8B-GGUF",
        revision: "6ab461498e2023f6e3c1baea90a8f0fe38ab64d0",
        file: "Qwen3.5-0.8B-Q4_K_M.gguf",
        bytes: 532_517_120,
        sha256: "bd258782e35f7f458f8aced1adc053e6e92e89bc735ba3be89d38a06121dc517",
        need_mib: (1283, 1343),
    },
];

impl ModelSpec {
    pub fn url(&self) -> String {
        format!(
            "https://huggingface.co/{}/resolve/{}/{}",
            self.repo, self.revision, self.file
        )
    }
}
