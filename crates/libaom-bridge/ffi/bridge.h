/* C ABI between the Rust side and libaom. Plain structs only: the Rust mirror
 * lives in src/ffi.rs and must stay field-for-field identical. */
#ifndef LUKISAN_LIBAOM_BRIDGE_H
#define LUKISAN_LIBAOM_BRIDGE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define LUKISAN_AOM_ERR_MSG_LEN 256

/* A negative value keeps the libaom default for the optional controls. */
typedef struct {
    uint32_t width;
    uint32_t height;
    uint32_t bit_depth;   /* 8, 10 or 12 */
    uint32_t subsampling; /* 0 = 4:2:0, 1 = 4:2:2, 2 = 4:4:4 */
    uint32_t monochrome;  /* 1 codes the luma plane only */
    uint32_t full_range;
    uint32_t color_primaries;
    uint32_t transfer;
    uint32_t matrix;
    uint32_t quantizer; /* 0..63 */
    uint32_t cpu_used;  /* 0..9 */
    uint32_t threads;
    int32_t tune;
    int32_t row_mt;
    int32_t tile_columns_log2;
    int32_t tile_rows_log2;
    int32_t auto_tiles; /* 1 lets libaom pick the tile layout from the threads */
    int32_t sharpness;
    int32_t deltaq_mode;
    int32_t enable_qm;
    int32_t qm_min;
    int32_t qm_max;
    uint32_t chroma_position; /* AV1 chroma_sample_position, 0 = unknown */
} lukisan_aom_config;

typedef struct {
    const void *planes[3]; /* Y, U, V; monochrome only reads Y */
    size_t strides[3];     /* in bytes */
    uint32_t wide;         /* the planes hold 16-bit samples */
} lukisan_aom_image;

typedef struct {
    uint8_t *data; /* one temporal unit, owned by the bridge */
    size_t size;
    int32_t error_code; /* 0 on success, else a libaom error or 1000 + */
    char error_message[LUKISAN_AOM_ERR_MSG_LEN];
} lukisan_aom_result;

/* Encodes one still frame. Never throws and always fills error_message on
 * failure. */
int32_t lukisan_aom_encode(const lukisan_aom_config *config, const lukisan_aom_image *image,
                           lukisan_aom_result *result);

void lukisan_aom_free(lukisan_aom_result *result);

const char *lukisan_aom_version(void);

#ifdef __cplusplus
}
#endif

#endif
