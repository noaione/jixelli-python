/* libaom still-image encode. Mirrors what libavif does around aom_codec_*:
 * all-intra usage, one frame, constant quantizer. */
#include "bridge.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "aom/aom_encoder.h"
#include "aom/aom_image.h"
#include "aom/aomcx.h"

#define ERR_BAD_CONFIG 1000
#define ERR_NO_MEMORY 1001
#define ERR_NO_OUTPUT 1002

static int32_t fail(lukisan_aom_result *result, int32_t code,
                    const char *message, const char *detail) {
    result->error_code = code;
    if (detail != NULL && detail[0] != '\0') {
        snprintf(result->error_message, LUKISAN_AOM_ERR_MSG_LEN, "%s: %s",
                 message, detail);
    } else {
        snprintf(result->error_message, LUKISAN_AOM_ERR_MSG_LEN, "%s", message);
    }
    return code;
}

static int32_t fail_ctx(lukisan_aom_result *result, aom_codec_ctx_t *ctx,
                        aom_codec_err_t error, const char *what) {
    const char *detail = aom_codec_error_detail(ctx);
    if (detail == NULL || detail[0] == '\0') {
        detail = aom_codec_err_to_string(error);
    }
    return fail(result, (int32_t)error, what, detail);
}

/* Applies one optional control; negative keeps the libaom default. */
static aom_codec_err_t control_if(aom_codec_ctx_t *ctx, int id, int32_t value) {
    if (value < 0) {
        return AOM_CODEC_OK;
    }
    return aom_codec_control(ctx, id, value);
}

/* The error detail lives in the context, so read it before destroying. */
#define CONTROL(ctx, id, value, what)                                          \
    do {                                                                       \
        aom_codec_err_t err_ = aom_codec_control(ctx, id, value);              \
        if (err_ != AOM_CODEC_OK) {                                            \
            int32_t code_ = fail_ctx(result, ctx, err_, what);                 \
            aom_codec_destroy(ctx);                                            \
            return code_;                                                      \
        }                                                                      \
    } while (0)

#define CONTROL_IF(ctx, id, value, what)                                       \
    do {                                                                       \
        aom_codec_err_t err_ = control_if(ctx, id, value);                     \
        if (err_ != AOM_CODEC_OK) {                                            \
            int32_t code_ = fail_ctx(result, ctx, err_, what);                 \
            aom_codec_destroy(ctx);                                            \
            return code_;                                                      \
        }                                                                      \
    } while (0)

static aom_img_fmt_t image_format(const lukisan_aom_config *config,
                                  uint32_t wide) {
    aom_img_fmt_t fmt = AOM_IMG_FMT_I420;
    if (!config->monochrome) {
        if (config->subsampling == 1) {
            fmt = AOM_IMG_FMT_I422;
        } else if (config->subsampling == 2) {
            fmt = AOM_IMG_FMT_I444;
        }
    }
    return wide ? (aom_img_fmt_t)(fmt | AOM_IMG_FMT_HIGHBITDEPTH) : fmt;
}

/* The AV1 profile follows from the sampling: 0 is 4:2:0 and monochrome up to
 * 10 bits, 1 is 4:4:4, 2 is 4:2:2 and every 12-bit stream. */
static unsigned int pick_profile(const lukisan_aom_config *config) {
    if (config->monochrome) {
        return config->bit_depth == 12 ? 2u : 0u;
    }
    if (config->subsampling == 2) {
        return config->bit_depth == 12 ? 2u : 1u;
    }
    if (config->subsampling == 1 || config->bit_depth == 12) {
        return 2u;
    }
    return 0u;
}

/* Appends every frame packet currently queued in the encoder. libaom drops the
 * queue at the start of the next encode call, so this runs after each one. */
static int collect_packets(aom_codec_ctx_t *ctx, uint8_t **data, size_t *size) {
    aom_codec_iter_t iterator = NULL;
    const aom_codec_cx_pkt_t *packet;
    while ((packet = aom_codec_get_cx_data(ctx, &iterator)) != NULL) {
        uint8_t *grown;
        if (packet->kind != AOM_CODEC_CX_FRAME_PKT) {
            continue;
        }
        grown = (uint8_t *)realloc(*data, *size + packet->data.frame.sz);
        if (grown == NULL) {
            return 0;
        }
        *data = grown;
        memcpy(*data + *size, packet->data.frame.buf, packet->data.frame.sz);
        *size += packet->data.frame.sz;
    }
    return 1;
}

int32_t lukisan_aom_encode(const lukisan_aom_config *config,
                           const lukisan_aom_image *image,
                           lukisan_aom_result *result) {
    static uint8_t dummy[1];
    aom_codec_ctx_t ctx;
    aom_codec_enc_cfg_t cfg;
    aom_image_t img;
    aom_codec_err_t error;
    uint8_t *data = NULL;
    size_t size = 0;
    int plane;

    memset(result, 0, sizeof(*result));
    if (config == NULL || image == NULL || config->width == 0 ||
        config->height == 0 || config->quantizer > 63 || config->cpu_used > 9 ||
        (config->bit_depth != 8 && config->bit_depth != 10 &&
         config->bit_depth != 12) ||
        config->subsampling > 2 ||
        (config->bit_depth > 8) != (image->wide != 0)) {
        return fail(result, ERR_BAD_CONFIG, "invalid bridge configuration",
                    NULL);
    }

    error = aom_codec_enc_config_default(aom_codec_av1_cx(), &cfg,
                                         AOM_USAGE_ALL_INTRA);
    if (error != AOM_CODEC_OK) {
        return fail(result, (int32_t)error, "no default encoder configuration",
                    aom_codec_err_to_string(error));
    }
    cfg.g_w = config->width;
    cfg.g_h = config->height;
    cfg.g_bit_depth = (aom_bit_depth_t)config->bit_depth;
    cfg.g_input_bit_depth = config->bit_depth;
    cfg.g_profile = pick_profile(config);
    cfg.g_threads = config->threads == 0 ? 1 : config->threads;
    cfg.g_limit = 1;
    cfg.g_lag_in_frames = 0;
    cfg.monochrome = config->monochrome ? 1 : 0;
    cfg.rc_end_usage = AOM_Q;
    cfg.rc_min_quantizer = config->quantizer;
    cfg.rc_max_quantizer = config->quantizer;

    error = aom_codec_enc_init(&ctx, aom_codec_av1_cx(), &cfg,
                               image->wide ? AOM_CODEC_USE_HIGHBITDEPTH : 0);
    if (error != AOM_CODEC_OK) {
        /* The context is not usable after a failed init, so skip its detail. */
        return fail(result, (int32_t)error, "encoder initialisation failed",
                    aom_codec_err_to_string(error));
    }

    CONTROL(&ctx, AOME_SET_CPUUSED, (int)config->cpu_used, "cpu-used");
    CONTROL(&ctx, AOME_SET_CQ_LEVEL, (int)config->quantizer, "cq-level");
    CONTROL(&ctx, AV1E_SET_COLOR_PRIMARIES, (int)config->color_primaries,
            "color primaries");
    CONTROL(&ctx, AV1E_SET_TRANSFER_CHARACTERISTICS, (int)config->transfer,
            "transfer characteristics");
    CONTROL(&ctx, AV1E_SET_MATRIX_COEFFICIENTS, (int)config->matrix,
            "matrix coefficients");
    CONTROL(&ctx, AV1E_SET_COLOR_RANGE, config->full_range ? 1 : 0,
            "colour range");
    CONTROL(&ctx, AV1E_SET_CHROMA_SAMPLE_POSITION, (int)config->chroma_position,
            "chroma sample position");
    CONTROL_IF(&ctx, AOME_SET_TUNING, config->tune, "tune");
    CONTROL_IF(&ctx, AV1E_SET_ROW_MT, config->row_mt, "row-mt");
    CONTROL_IF(&ctx, AV1E_SET_TILE_COLUMNS, config->tile_columns_log2,
               "tile columns");
    CONTROL_IF(&ctx, AV1E_SET_TILE_ROWS, config->tile_rows_log2, "tile rows");
    CONTROL_IF(&ctx, AV1E_SET_AUTO_TILES, config->auto_tiles, "auto tiles");
    CONTROL_IF(&ctx, AOME_SET_SHARPNESS, config->sharpness, "sharpness");
    CONTROL_IF(&ctx, AV1E_SET_DELTAQ_MODE, config->deltaq_mode, "deltaq mode");
    CONTROL_IF(&ctx, AV1E_SET_ENABLE_QM, config->enable_qm,
               "quantizer matrices");
    CONTROL_IF(&ctx, AV1E_SET_QM_MIN, config->qm_min, "qm min");
    CONTROL_IF(&ctx, AV1E_SET_QM_MAX, config->qm_max, "qm max");

    /* The pointer is never dereferenced: aom_img_wrap only derives geometry
     * from it, and the planes are replaced right below. */
    if (aom_img_wrap(&img, image_format(config, image->wide), config->width,
                     config->height, 1, dummy) == NULL) {
        aom_codec_destroy(&ctx);
        return fail(result, ERR_BAD_CONFIG, "unsupported image geometry", NULL);
    }
    for (plane = 0; plane < 3; plane++) {
        img.planes[plane] = (unsigned char *)image->planes[plane];
        img.stride[plane] = (int)image->strides[plane];
    }
    img.monochrome = config->monochrome ? 1 : 0;
    img.csp = (aom_chroma_sample_position_t)config->chroma_position;
    img.cp = (aom_color_primaries_t)config->color_primaries;
    img.tc = (aom_transfer_characteristics_t)config->transfer;
    img.mc = (aom_matrix_coefficients_t)config->matrix;
    img.range = config->full_range ? AOM_CR_FULL_RANGE : AOM_CR_STUDIO_RANGE;

    error = aom_codec_encode(&ctx, &img, 0, 1, 0);
    if (error != AOM_CODEC_OK) {
        error = (aom_codec_err_t)fail_ctx(result, &ctx, error, "encode failed");
        aom_codec_destroy(&ctx);
        return (int32_t)error;
    }
    if (!collect_packets(&ctx, &data, &size)) {
        free(data);
        aom_codec_destroy(&ctx);
        return fail(result, ERR_NO_MEMORY, "out of memory", NULL);
    }
    /* A second call with no image flushes whatever the encoder still holds. */
    error = aom_codec_encode(&ctx, NULL, 0, 1, 0);
    if (error != AOM_CODEC_OK) {
        error = (aom_codec_err_t)fail_ctx(result, &ctx, error, "flush failed");
        free(data);
        aom_codec_destroy(&ctx);
        return (int32_t)error;
    }
    if (!collect_packets(&ctx, &data, &size)) {
        free(data);
        aom_codec_destroy(&ctx);
        return fail(result, ERR_NO_MEMORY, "out of memory", NULL);
    }
    aom_codec_destroy(&ctx);

    if (data == NULL || size == 0) {
        free(data);
        return fail(result, ERR_NO_OUTPUT, "the encoder produced no frame",
                    NULL);
    }
    result->data = data;
    result->size = size;
    return 0;
}

void lukisan_aom_free(lukisan_aom_result *result) {
    if (result != NULL) {
        free(result->data);
        result->data = NULL;
        result->size = 0;
    }
}

const char *lukisan_aom_version(void) { return aom_codec_version_str(); }
