/// How a renderer scales the picture to the part of the window it fills
/// (`docs/decisions/m9-scaling-filter.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScalingFilter {
    /// The GPU's bilinear filtering.
    #[default]
    Bilinear,
    /// Catmull-Rom's bicubic filter.
    CatmullRom,
    /// AMD's FSR 1 edge-adaptive upscaling (EASU) when the picture is
    /// drawn at its size or larger; Catmull-Rom when it is drawn smaller.
    Fsr1,
    /// As [`Self::Fsr1`], then FSR 1's sharpening (RCAS) when the picture is
    /// drawn at its size or larger.
    Fsr1Sharpened,
    /// Lanczos with three lobes.
    Lanczos3,
    /// NVIDIA Image Scaling (NVScaler) at sharpness 0 when the picture is
    /// drawn at its size or larger; Catmull-Rom when it is drawn smaller.
    Nis,
    /// As [`Self::Nis`], at sharpness 0.5.
    NisSharpened,
}
