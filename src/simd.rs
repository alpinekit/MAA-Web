use serde::Serialize;
use sha2::{Digest, Sha256};
use std::time::Instant;

#[derive(Debug, Clone, Serialize)]
pub struct CpuCapabilities {
    pub arch: String,
    pub active_tier: String,
    pub avx512f: bool,
    pub avx512bw: bool,
    pub avx512vl: bool,
    pub avx512_vnni: bool,
    pub avx2: bool,
    pub fma: bool,
    pub bmi2: bool,
    pub sse4_2: bool,
    pub ssse3: bool,
    pub aes: bool,
    pub pclmulqdq: bool,
    pub sha: bool,
    pub neon: bool,
    pub cores: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct SimdBenchmarkResult {
    pub capabilities: CpuCapabilities,
    pub bgr_to_rgba_1080p_us: u128,
    pub frame_diff_sad_1080p_us: u128,
    pub crc32_4mb_us: u128,
    pub sha256_4mb_us: u128,
    pub throughput_gb_per_sec: f64,
}

pub fn detect_capabilities() -> CpuCapabilities {
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);

    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    {
        let avx512f = std::arch::is_x86_feature_detected!("avx512f");
        let avx512bw = std::arch::is_x86_feature_detected!("avx512bw");
        let avx512vl = std::arch::is_x86_feature_detected!("avx512vl");
        let avx512_vnni = std::arch::is_x86_feature_detected!("avx512vnni");
        let avx2 = std::arch::is_x86_feature_detected!("avx2");
        let fma = std::arch::is_x86_feature_detected!("fma");
        let bmi2 = std::arch::is_x86_feature_detected!("bmi2");
        let sse4_2 = std::arch::is_x86_feature_detected!("sse4.2");
        let ssse3 = std::arch::is_x86_feature_detected!("ssse3");
        let aes = std::arch::is_x86_feature_detected!("aes");
        let pclmulqdq = std::arch::is_x86_feature_detected!("pclmulqdq");
        let sha = std::arch::is_x86_feature_detected!("sha");

        let active_tier = if avx512bw && avx512vl {
            "AVX-512"
        } else if avx2 {
            "AVX2"
        } else if sse4_2 && ssse3 {
            "SSE4.2"
        } else {
            "Scalar"
        };

        CpuCapabilities {
            arch: std::env::consts::ARCH.to_string(),
            active_tier: active_tier.to_string(),
            avx512f,
            avx512bw,
            avx512vl,
            avx512_vnni,
            avx2,
            fma,
            bmi2,
            sse4_2,
            ssse3,
            aes,
            pclmulqdq,
            sha,
            neon: false,
            cores,
        }
    }

    #[cfg(target_arch = "aarch64")]
    {
        let neon = std::arch::is_aarch64_feature_detected!("neon");
        let aes = std::arch::is_aarch64_feature_detected!("aes");
        let sha = std::arch::is_aarch64_feature_detected!("sha2");
        CpuCapabilities {
            arch: "aarch64".to_string(),
            active_tier: if neon { "NEON" } else { "Scalar" }.to_string(),
            avx512f: false,
            avx512bw: false,
            avx512vl: false,
            avx512_vnni: false,
            avx2: false,
            fma: false,
            bmi2: false,
            sse4_2: false,
            ssse3: false,
            aes,
            pclmulqdq: false,
            sha,
            neon,
            cores,
        }
    }

    #[cfg(not(any(target_arch = "x86", target_arch = "x86_64", target_arch = "aarch64")))]
    {
        CpuCapabilities {
            arch: std::env::consts::ARCH.to_string(),
            active_tier: "Scalar".to_string(),
            avx512f: false,
            avx512bw: false,
            avx512vl: false,
            avx512_vnni: false,
            avx2: false,
            fma: false,
            bmi2: false,
            sse4_2: false,
            ssse3: false,
            aes: false,
            pclmulqdq: false,
            sha: false,
            neon: false,
            cores,
        }
    }
}

/// Convert packed BGR24 image buffer into RGBA32 using CPU SIMD intrinsics.
pub fn bgr_to_rgba_simd(src_bgr: &[u8], dst_rgba: &mut [u8]) {
    let pixels = (src_bgr.len() / 3).min(dst_rgba.len() / 4);
    if pixels == 0 {
        return;
    }

    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("avx2") && pixels >= 16 {
            // SAFETY: AVX2 availability verified by runtime check.
            unsafe {
                bgr_to_rgba_avx2(src_bgr, dst_rgba, pixels);
            }
            return;
        }
        if std::arch::is_x86_feature_detected!("ssse3") && pixels >= 8 {
            // SAFETY: SSSE3 availability verified by runtime check.
            unsafe {
                bgr_to_rgba_ssse3(src_bgr, dst_rgba, pixels);
            }
            return;
        }
    }

    bgr_to_rgba_scalar(src_bgr, dst_rgba, pixels);
}

#[inline]
fn bgr_to_rgba_scalar(src_bgr: &[u8], dst_rgba: &mut [u8], pixels: usize) {
    for i in 0..pixels {
        let s = i * 3;
        let d = i * 4;
        dst_rgba[d] = src_bgr[s + 2];
        dst_rgba[d + 1] = src_bgr[s + 1];
        dst_rgba[d + 2] = src_bgr[s];
        dst_rgba[d + 3] = 255;
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "ssse3")]
unsafe fn bgr_to_rgba_ssse3(src_bgr: &[u8], dst_rgba: &mut [u8], pixels: usize) {
    use std::arch::x86_64::*;

    // Process 4 pixels (12 BGR bytes -> 16 RGBA bytes) at a time using _mm_shuffle_epi8.
    let mask = _mm_setr_epi8(2, 1, 0, -1, 5, 4, 3, -1, 8, 7, 6, -1, 11, 10, 9, -1);
    let alpha = _mm_set1_epi32(0xFF00_0000u32 as i32);

    let mut i = 0usize;
    while i + 5 <= pixels {
        // Safe to load 16 bytes because at least 15 bytes remain (5 * 3 = 15 -> actually need >= 6 pixels for 16-byte load).
        if i + 6 > pixels {
            break;
        }
        let s_ptr = src_bgr.as_ptr().add(i * 3) as *const __m128i;
        let d_ptr = dst_rgba.as_mut_ptr().add(i * 4) as *mut __m128i;
        let v = _mm_loadu_si128(s_ptr);
        let shuffled = _mm_shuffle_epi8(v, mask);
        let out = _mm_or_si128(shuffled, alpha);
        _mm_storeu_si128(d_ptr, out);
        i += 4;
    }
    if i < pixels {
        bgr_to_rgba_scalar(&src_bgr[i * 3..], &mut dst_rgba[i * 4..], pixels - i);
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn bgr_to_rgba_avx2(src_bgr: &[u8], dst_rgba: &mut [u8], pixels: usize) {
    use std::arch::x86_64::*;

    // Process 8 pixels (24 BGR bytes -> 32 RGBA bytes) per iteration with 256-bit AVX2.
    let mask = _mm256_setr_epi8(
        2, 1, 0, -1, 5, 4, 3, -1, 8, 7, 6, -1, 11, 10, 9, -1,
        2, 1, 0, -1, 5, 4, 3, -1, 8, 7, 6, -1, 11, 10, 9, -1,
    );
    let alpha = _mm256_set1_epi32(0xFF00_0000u32 as i32);

    let mut i = 0usize;
    while i + 11 <= pixels {
        let base = src_bgr.as_ptr().add(i * 3);
        let lo = _mm_loadu_si128(base as *const __m128i);
        let hi = _mm_loadu_si128(base.add(12) as *const __m128i);
        let combined = _mm256_set_m128i(hi, lo);
        let shuffled = _mm256_shuffle_epi8(combined, mask);
        let out = _mm256_or_si256(shuffled, alpha);
        _mm256_storeu_si256(dst_rgba.as_mut_ptr().add(i * 4) as *mut __m256i, out);
        i += 8;
    }
    if i < pixels {
        bgr_to_rgba_ssse3(&src_bgr[i * 3..], &mut dst_rgba[i * 4..], pixels - i);
    }
}

/// Compute Sum of Absolute Differences (SAD) between two raw image frames using AVX-512 / AVX2 / SSE2.
pub fn frame_diff_sad_simd(prev: &[u8], curr: &[u8]) -> u64 {
    let len = prev.len().min(curr.len());
    if len == 0 {
        return 0;
    }

    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("avx512bw") && len >= 64 {
            // SAFETY: AVX-512BW verified by runtime check.
            return unsafe { frame_diff_sad_avx512(prev, curr, len) };
        }
        if std::arch::is_x86_feature_detected!("avx2") && len >= 32 {
            // SAFETY: AVX2 verified by runtime check.
            return unsafe { frame_diff_sad_avx2(prev, curr, len) };
        }
    }

    prev[..len]
        .iter()
        .zip(&curr[..len])
        .map(|(&a, &b)| a.abs_diff(b) as u64)
        .sum()
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx512bw")]
unsafe fn frame_diff_sad_avx512(prev: &[u8], curr: &[u8], len: usize) -> u64 {
    use std::arch::x86_64::*;

    let mut acc = _mm512_setzero_si512();
    let mut i = 0usize;
    while i + 64 <= len {
        let a = _mm512_loadu_si512(prev.as_ptr().add(i) as *const __m512i);
        let b = _mm512_loadu_si512(curr.as_ptr().add(i) as *const __m512i);
        let sad = _mm512_sad_epu8(a, b);
        acc = _mm512_add_epi64(acc, sad);
        i += 64;
    }
    let mut tmp = [0u64; 8];
    _mm512_storeu_si512(tmp.as_mut_ptr() as *mut __m512i, acc);
    let mut total: u64 = tmp.iter().sum();
    while i < len {
        total += prev[i].abs_diff(curr[i]) as u64;
        i += 1;
    }
    total
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn frame_diff_sad_avx2(prev: &[u8], curr: &[u8], len: usize) -> u64 {
    use std::arch::x86_64::*;

    let mut acc = _mm256_setzero_si256();
    let mut i = 0usize;
    while i + 32 <= len {
        let a = _mm256_loadu_si256(prev.as_ptr().add(i) as *const __m256i);
        let b = _mm256_loadu_si256(curr.as_ptr().add(i) as *const __m256i);
        let sad = _mm256_sad_epu8(a, b);
        acc = _mm256_add_epi64(acc, sad);
        i += 32;
    }
    let mut tmp = [0u64; 4];
    _mm256_storeu_si256(tmp.as_mut_ptr() as *mut __m256i, acc);
    let mut total: u64 = tmp.iter().sum();
    while i < len {
        total += prev[i].abs_diff(curr[i]) as u64;
        i += 1;
    }
    total
}

/// Hardware-accelerated CRC32C/IEEE checksum.
#[inline]
pub fn crc32_fast(data: &[u8]) -> u32 {
    crc32fast::hash(data)
}

/// Hardware-accelerated SHA-256 hex digest.
pub fn sha256_hex_fast(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Parse JSON via simd-json when mutable slice is available, falling back to serde_json.
pub fn parse_json_value_fast(mut raw: Vec<u8>) -> anyhow::Result<serde_json::Value> {
    match simd_json::serde::from_slice::<serde_json::Value>(&mut raw) {
        Ok(v) => Ok(v),
        Err(_) => Ok(serde_json::from_slice::<serde_json::Value>(&raw)?),
    }
}

/// Run micro-benchmark verifying active SIMD kernels on 1080p frame & 4MB payload.
pub fn run_simd_benchmark() -> SimdBenchmarkResult {
    let capabilities = detect_capabilities();
    let pixels = 1920 * 1080;
    let src_bgr = vec![0x5Au8; pixels * 3];
    let src_bgr_b = vec![0x5Bu8; pixels * 3];
    let mut dst_rgba = vec![0u8; pixels * 4];

    let t0 = Instant::now();
    bgr_to_rgba_simd(&src_bgr, &mut dst_rgba);
    let bgr_to_rgba_1080p_us = t0.elapsed().as_micros().max(1);

    let t1 = Instant::now();
    let _sad = frame_diff_sad_simd(&src_bgr, &src_bgr_b);
    let frame_diff_sad_1080p_us = t1.elapsed().as_micros().max(1);

    let payload = vec![0xA5u8; 4 * 1024 * 1024];
    let t2 = Instant::now();
    let _crc = crc32_fast(&payload);
    let crc32_4mb_us = t2.elapsed().as_micros().max(1);

    let t3 = Instant::now();
    let _sha = sha256_hex_fast(&payload);
    let sha256_4mb_us = t3.elapsed().as_micros().max(1);

    let bytes_processed = (pixels * 3) as f64;
    let throughput_gb_per_sec = (bytes_processed / (bgr_to_rgba_1080p_us as f64 * 1e-6)) / 1e9;

    SimdBenchmarkResult {
        capabilities,
        bgr_to_rgba_1080p_us,
        frame_diff_sad_1080p_us,
        crc32_4mb_us,
        sha256_4mb_us,
        throughput_gb_per_sec,
    }
}
