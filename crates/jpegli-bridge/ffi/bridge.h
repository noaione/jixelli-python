#ifndef JIXELLI_JPEGLI_BRIDGE_H
#define JIXELLI_JPEGLI_BRIDGE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Fixed-size error buffer so the bridge never allocates on the error path. */
#define JIXELLI_JPEG_ERR_MSG_LEN 256

/*
 * Input colour space of the pixel buffer. These map one-to-one onto the
 * libjpeg-turbo J_COLOR_SPACE values that jpegli's fork compiles against
 * (JCS_EXT_* and JCS_ALPHA_EXTENSIONS are enabled in its jpeglib.h).
 */
typedef enum jixelli_jpeg_colorspace
{
    JIXELLI_CS_GRAY = 0,
    JIXELLI_CS_RGB,
    JIXELLI_CS_YCBCR,
    JIXELLI_CS_CMYK,
    JIXELLI_CS_YCCK,
    JIXELLI_CS_EXT_RGB,
    JIXELLI_CS_EXT_RGBX,
    JIXELLI_CS_EXT_BGR,
    JIXELLI_CS_EXT_BGRX,
    JIXELLI_CS_EXT_XBGR,
    JIXELLI_CS_EXT_XRGB,
    JIXELLI_CS_EXT_RGBA,
    JIXELLI_CS_EXT_BGRA,
    JIXELLI_CS_EXT_ABGR,
    JIXELLI_CS_EXT_ARGB
} jixelli_jpeg_colorspace;

/* Chroma subsampling. AUTO lets jpegli's distance heuristics decide. */
typedef enum jixelli_jpeg_subsampling
{
    JIXELLI_SS_AUTO = 0,
    JIXELLI_SS_444,
    JIXELLI_SS_440,
    JIXELLI_SS_422,
    JIXELLI_SS_420
} jixelli_jpeg_subsampling;

/* Sample type of the interleaved input buffer (output is always 8 bits). */
typedef enum jixelli_jpeg_datatype
{
    JIXELLI_DT_U8 = 0,
    JIXELLI_DT_U16,
    JIXELLI_DT_F32
} jixelli_jpeg_datatype;

/* Maximum scans accepted in a custom progressive script. */
#define JIXELLI_JPEG_MAX_SCANS 128

/*
 * One progressive scan. Components are indices into the encoder's component
 * array; up to four may share a DC scan, while AC scans must name exactly one.
 */
typedef struct jixelli_jpeg_scan {
    int num_components; /* 1..4 */
    int components[4];  /* ascending component indices */
    int ss;             /* spectral start, 0..63 */
    int se;             /* spectral end, ss..63 */
    int ah;             /* successive approximation high bit, 0..10 */
    int al;             /* successive approximation low bit, 0..10 */
} jixelli_jpeg_scan;

/*
 * Encoder configuration. Scalars use -1 (or 0 for sizes) as the "leave the
 * library default" sentinel; the Rust wrapper never passes anything else.
 */
typedef struct jixelli_jpeg_config {
    int width;            /* pixels, 1..65500 */
    int height;           /* pixels, 1..65500 */
    int quality;          /* 1..100, 0 = unused */
    float distance;       /* > 0, <= 0 = unused */
    float psnr_target;    /* > 0 enables jpegli_set_psnr */
    float psnr_tolerance; /* jpegli_set_psnr tuning */
    float psnr_min_distance;
    float psnr_max_distance;
    int colorspace;               /* jixelli_jpeg_colorspace */
    int subsampling;              /* jixelli_jpeg_subsampling */
    int datatype;                 /* jixelli_jpeg_datatype */
    int progressive_level;        /* 0..2 */
    int optimize_coding;          /* 0/1 */
    int aq_mode;                  /* 0..2, -1 = library default */
    float aq_scale;               /* >= 0, < 0 = auto */
    int visual_energy_correction; /* -1 = derive from aq_mode, else 0/1 */
    int energy_based_rdoq;        /* -1 = derive from aq_mode, else 0/1 */
    int wasserstein_quant;        /* 0/1 */
    int std_quant;                /* 0/1 */
    int sharp_yuv;                /* 0/1 */
    float color_shift_correction; /* 0..1, < 0 = auto-detect from pixels */
    int rgb_colorspace;           /* 0/1: encode in RGB rather than YCbCr */
    int force_yuv;                /* 0/1: stay YCbCr at quality 100 instead of switching to RGB */
    int cicp_transfer_function;   /* -1 = derive from ICC / default */
    int smoothing_factor;         /* 0..100 */
    int x_dpi;                    /* 0 = leave default */
    int y_dpi;                    /* 0 = leave default */
    int density_unit;             /* -1 = leave default, else 0/1/2 */
    int write_jfif;               /* -1 = leave default, else 0/1 */
    int restart_interval;         /* 0..65535 */
    const unsigned char *icc;     /* optional ICC profile bytes */
    size_t icc_len;
    const unsigned char *app_markers; /* raw concatenated APPn segments */
    size_t app_markers_len;
    const jixelli_jpeg_scan *scans; /* NULL = use progressive_level */
    int num_scans;
    int progressive_search; /* 0/1: run mozjpeg-style scan-script search */
    int threads;            /* 0 = auto (capped by hardware concurrency), >= 1 caps workers */
} jixelli_jpeg_config;

/* Options for jixelli_jpeg_optimize. Zero optimise_huffman/keep_* default to
 * the safe values in the bridge when `config` is NULL. */
typedef struct jixelli_optimize_config {
    int progressive_search;         /* 0/1: run the mozjpeg-style scan search */
    int progressive_level;          /* 0..2, used when the search is off */
    const jixelli_jpeg_scan *scans; /* NULL = use progressive_level */
    int num_scans;
    int optimize_huffman; /* 0/1 */
    int restart_interval; /* 0..65535 */
    int keep_icc;         /* copy APP2 ICC_PROFILE markers */
    int keep_exif;        /* copy APP1 Exif markers */
    int keep_xmp;         /* copy APP1 XMP markers */
    int keep_comments;    /* copy COM markers */
    int threads;          /* 0 = auto (capped by hardware concurrency), >= 1 caps workers */
} jixelli_optimize_config;

typedef struct jixelli_jpeg_result {
    unsigned char *data; /* malloc'ed JPEG bytes, freed by jixelli_jpeg_free_result */
    size_t size;
    int success;    /* 1 = data is valid */
    int error_code; /* libjpeg JERR_* code, or a JIXELLI_ERR_* value */
    char error_message[JIXELLI_JPEG_ERR_MSG_LEN];
} jixelli_jpeg_result;

typedef struct jixelli_jpeg_version {
    uint32_t major;
    uint32_t minor;
    uint32_t patch;
    uint32_t libjpeg_version;
} jixelli_jpeg_version;

/*
 * Encodes one interleaved image. `pixels` must hold
 * width * height * components * (1|2|4) bytes according to the colour space
 * and data type; the bridge does not know the buffer length.
 */
jixelli_jpeg_result jixelli_jpeg_encode(const void *pixels, const jixelli_jpeg_config *config);

/*
 * Losslessly re-encodes a JPEG: the quantized coefficients and markers are
 * copied, the Huffman tables are optimized and the smallest progressive
 * script found by the scan search is used. Decoded pixels are unchanged.
 */
jixelli_jpeg_result jixelli_jpeg_optimize(const unsigned char *data, size_t size,
                                          const jixelli_optimize_config *config);
/* Frees the buffer owned by a successful result. Safe on failed results. */
void jixelli_jpeg_free_result(jixelli_jpeg_result result);

/* Maps a libjpeg-style quality (1..100) onto jpegli's butteraugli distance. */
float jixelli_jpeg_quality_to_distance(int quality);

/* Writes the encoder version (jpegli 0.2.0 + JPEG_LIB_VERSION). */
void jixelli_jpeg_get_version(jixelli_jpeg_version *out_version);

#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* JIXELLI_JPEGLI_BRIDGE_H */
