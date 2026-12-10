#ifndef LUKISAN_JPEGLI_BRIDGE_H
#define LUKISAN_JPEGLI_BRIDGE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Fixed-size error buffer so the bridge never allocates on the error path. */
#define LUKISAN_JPEG_ERR_MSG_LEN 256

/*
 * Input colour space of the pixel buffer. These map one-to-one onto the
 * libjpeg-turbo J_COLOR_SPACE values that jpegli's fork compiles against
 * (JCS_EXT_* and JCS_ALPHA_EXTENSIONS are enabled in its jpeglib.h).
 */
typedef enum lukisan_jpeg_colorspace
{
    LUKISAN_CS_GRAY = 0,
    LUKISAN_CS_RGB,
    LUKISAN_CS_YCBCR,
    LUKISAN_CS_CMYK,
    LUKISAN_CS_YCCK,
    LUKISAN_CS_EXT_RGB,
    LUKISAN_CS_EXT_RGBX,
    LUKISAN_CS_EXT_BGR,
    LUKISAN_CS_EXT_BGRX,
    LUKISAN_CS_EXT_XBGR,
    LUKISAN_CS_EXT_XRGB,
    LUKISAN_CS_EXT_RGBA,
    LUKISAN_CS_EXT_BGRA,
    LUKISAN_CS_EXT_ABGR,
    LUKISAN_CS_EXT_ARGB
} lukisan_jpeg_colorspace;

/* Chroma subsampling. AUTO lets jpegli's distance heuristics decide. */
typedef enum lukisan_jpeg_subsampling
{
    LUKISAN_SS_AUTO = 0,
    LUKISAN_SS_444,
    LUKISAN_SS_440,
    LUKISAN_SS_422,
    LUKISAN_SS_420
} lukisan_jpeg_subsampling;

/* Sample type of the interleaved input buffer (output is always 8 bits). */
typedef enum lukisan_jpeg_datatype
{
    LUKISAN_DT_U8 = 0,
    LUKISAN_DT_U16,
    LUKISAN_DT_F32
} lukisan_jpeg_datatype;

/* Maximum scans accepted in a custom progressive script. */
#define LUKISAN_JPEG_MAX_SCANS 128

/*
 * One progressive scan. Components are indices into the encoder's component
 * array; up to four may share a DC scan, while AC scans must name exactly one.
 */
typedef struct lukisan_jpeg_scan {
    int num_components; /* 1..4 */
    int components[4];  /* ascending component indices */
    int ss;             /* spectral start, 0..63 */
    int se;             /* spectral end, ss..63 */
    int ah;             /* successive approximation high bit, 0..10 */
    int al;             /* successive approximation low bit, 0..10 */
} lukisan_jpeg_scan;

/*
 * Encoder configuration. Scalars use -1 (or 0 for sizes) as the "leave the
 * library default" sentinel; the Rust wrapper never passes anything else.
 */
typedef struct lukisan_jpeg_config {
    int width;            /* pixels, 1..65500 */
    int height;           /* pixels, 1..65500 */
    int quality;          /* 1..100, 0 = unused */
    float distance;       /* > 0, <= 0 = unused */
    float psnr_target;    /* > 0 enables jpegli_set_psnr */
    float psnr_tolerance; /* jpegli_set_psnr tuning */
    float psnr_min_distance;
    float psnr_max_distance;
    int colorspace;               /* lukisan_jpeg_colorspace */
    int subsampling;              /* lukisan_jpeg_subsampling */
    int datatype;                 /* lukisan_jpeg_datatype */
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
    const lukisan_jpeg_scan *scans; /* NULL = use progressive_level */
    int num_scans;
    int progressive_search; /* 0/1: run mozjpeg-style scan-script search */
    int threads;            /* 0 = auto (capped by hardware concurrency), >= 1 caps workers */
    /* Optional base quantisation tables, 64 entries each in natural (row-major)
     * order. They replace jpegli's tables and are scaled by the distance the
     * way the standard tables are. Both or neither; NULL = jpegli's tables. */
    const unsigned short *quant_luma;
    const unsigned short *quant_chroma;
    /* 0/1: encode in jpegli's XYB colour space (sRGB input only) and embed the
     * XYB ICC profile, like cjpegli --xyb. */
    int xyb;
} lukisan_jpeg_config;

/* Options for lukisan_jpeg_optimize. Zero optimise_huffman/keep_* default to
 * the safe values in the bridge when `config` is NULL. */
typedef struct lukisan_optimize_config {
    int progressive_search;         /* 0/1: run the mozjpeg-style scan search */
    int progressive_level;          /* 0..2, used when the search is off */
    const lukisan_jpeg_scan *scans; /* NULL = use progressive_level */
    int num_scans;
    int optimize_huffman; /* 0/1 */
    int restart_interval; /* 0..65535 */
    int keep_icc;         /* copy APP2 ICC_PROFILE markers */
    int keep_exif;        /* copy APP1 Exif markers */
    int keep_xmp;         /* copy APP1 XMP markers */
    int keep_comments;    /* copy COM markers */
    int threads;          /* 0 = auto (capped by hardware concurrency), >= 1 caps workers */
    int grayscale;        /* 0/1: drop chroma losslessly (jpegtran -grayscale) */
    int convert_rgb;      /* 0/1: re-encode RGB JPEGs as YCbCr */
} lukisan_optimize_config;

typedef struct lukisan_jpeg_result {
    unsigned char *data; /* malloc'ed JPEG bytes, freed by lukisan_jpeg_free_result */
    size_t size;
    int success;    /* 1 = data is valid */
    int error_code; /* libjpeg JERR_* code, or a LUKISAN_ERR_* value */
    char error_message[LUKISAN_JPEG_ERR_MSG_LEN];
} lukisan_jpeg_result;

typedef struct lukisan_jpeg_version {
    uint32_t major;
    uint32_t minor;
    uint32_t patch;
    uint32_t libjpeg_version;
} lukisan_jpeg_version;

/*
 * Encodes one interleaved image. `pixels` must hold
 * width * height * components * (1|2|4) bytes according to the colour space
 * and data type; the bridge does not know the buffer length.
 */
lukisan_jpeg_result lukisan_jpeg_encode(const void *pixels, const lukisan_jpeg_config *config);

/*
 * Losslessly re-encodes a JPEG: the quantized coefficients and markers are
 * copied, the Huffman tables are optimized and the smallest progressive
 * script found by the scan search is used. With convert_rgb, RGB JPEGs are
 * decoded and re-encoded as YCbCr; pixels may change and the file may grow.
 */
lukisan_jpeg_result lukisan_jpeg_optimize(const unsigned char *data, size_t size,
                                          const lukisan_optimize_config *config);
/* Frees the buffer owned by a successful result. Safe on failed results. */
void lukisan_jpeg_free_result(lukisan_jpeg_result result);

/* Maps a libjpeg-style quality (1..100) onto jpegli's butteraugli distance. */
float lukisan_jpeg_quality_to_distance(int quality);

/* Writes the encoder version (jpegli 0.2.0 + JPEG_LIB_VERSION). */
void lukisan_jpeg_get_version(lukisan_jpeg_version *out_version);

#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* LUKISAN_JPEGLI_BRIDGE_H */
