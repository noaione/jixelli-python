#include "bridge.h"

#include <algorithm>
#include <cmath>
#include <csetjmp>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>

#include <jpeglib.h>
#include <lib/jpegli/encode.h>

#define JIXELLI_SUCCESS 1
#define JIXELLI_ERROR 0

/* Custom error codes; the rest come from libjpeg's JERR_* space. */
#define JIXELLI_ERR_BAD_COLORSPACE 10
#define JIXELLI_ERR_BAD_INPUT 90
#define JIXELLI_ERR_BAD_DPI 91

namespace {

constexpr int kDefaultQuality = 90;
constexpr float kDefaultDistance = 1.0f;
constexpr int kDefaultProgressiveLevel = 2;
constexpr int kDefaultAqMode = 2;
constexpr int kUnknownTransferFunction = 2;
constexpr int kIccMarker = 0xe2;
constexpr unsigned char kIccSignature[12] = {0x49, 0x43, 0x43, 0x5f, 0x50, 0x52,
                                             0x4f, 0x46, 0x49, 0x4c, 0x45, 0x00};
constexpr unsigned char kCicpTagSignature[4] = {0x63, 0x69, 0x63, 0x70};
constexpr size_t kCicpTagSize = 12;

struct JixelliErrorManager {
    struct jpeg_error_mgr pub;
    jmp_buf jump_buffer;
    char last_error_msg[JIXELLI_JPEG_ERR_MSG_LEN];
};

void jixelli_error_exit(j_common_ptr cinfo)
{
    auto *err = reinterpret_cast<JixelliErrorManager *>(cinfo->err);
    (*cinfo->err->format_message)(cinfo, err->last_error_msg);
    longjmp(err->jump_buffer, 1);
}

/* Safe bounded string copy (never leaves a non-terminated buffer). */
void strcopy(char *dest, const char *src)
{
    size_t len = std::strlen(src);
    if (len >= JIXELLI_JPEG_ERR_MSG_LEN) {
        len = JIXELLI_JPEG_ERR_MSG_LEN - 1;
    }
    std::memcpy(dest, src, len);
    dest[len] = '\0';
}

void fail(jixelli_jpeg_result *result, int code, const char *message)
{
    result->success = JIXELLI_ERROR;
    result->error_code = code;
    strcopy(result->error_message, message);
}

uint32_t load_be32(const unsigned char *p)
{
    return (static_cast<uint32_t>(p[0]) << 24) | (static_cast<uint32_t>(p[1]) << 16) |
           (static_cast<uint32_t>(p[2]) << 8) | static_cast<uint32_t>(p[3]);
}

J_COLOR_SPACE to_jpeg_colorspace(int colorspace)
{
    switch (colorspace) {
    case JIXELLI_CS_GRAY:
        return JCS_GRAYSCALE;
    case JIXELLI_CS_RGB:
        return JCS_RGB;
    case JIXELLI_CS_YCBCR:
        return JCS_YCbCr;
    case JIXELLI_CS_CMYK:
        return JCS_CMYK;
    case JIXELLI_CS_YCCK:
        return JCS_YCCK;
    case JIXELLI_CS_EXT_RGB:
        return JCS_EXT_RGB;
    case JIXELLI_CS_EXT_RGBX:
        return JCS_EXT_RGBX;
    case JIXELLI_CS_EXT_BGR:
        return JCS_EXT_BGR;
    case JIXELLI_CS_EXT_BGRX:
        return JCS_EXT_BGRX;
    case JIXELLI_CS_EXT_XBGR:
        return JCS_EXT_XBGR;
    case JIXELLI_CS_EXT_XRGB:
        return JCS_EXT_XRGB;
    case JIXELLI_CS_EXT_RGBA:
        return JCS_EXT_RGBA;
    case JIXELLI_CS_EXT_BGRA:
        return JCS_EXT_BGRA;
    case JIXELLI_CS_EXT_ABGR:
        return JCS_EXT_ABGR;
    case JIXELLI_CS_EXT_ARGB:
        return JCS_EXT_ARGB;
    default:
        return JCS_UNKNOWN;
    }
}

int input_components(J_COLOR_SPACE colorspace)
{
    switch (colorspace) {
    case JCS_GRAYSCALE:
        return 1;
    case JCS_RGB:
    case JCS_YCbCr:
    case JCS_EXT_RGB:
    case JCS_EXT_BGR:
        return 3;
    case JCS_CMYK:
    case JCS_YCCK:
    case JCS_EXT_RGBX:
    case JCS_EXT_BGRX:
    case JCS_EXT_XBGR:
    case JCS_EXT_XRGB:
    case JCS_EXT_RGBA:
    case JCS_EXT_BGRA:
    case JCS_EXT_ABGR:
    case JCS_EXT_ARGB:
        return 4;
    default:
        return 0;
    }
}

size_t bytes_per_sample(int datatype)
{
    switch (datatype) {
    case JIXELLI_DT_U16:
        return 2;
    case JIXELLI_DT_F32:
        return 4;
    default:
        return 1;
    }
}

JpegliDataType to_jpegli_datatype(int datatype)
{
    switch (datatype) {
    case JIXELLI_DT_U16:
        return JPEGLI_TYPE_UINT16;
    case JIXELLI_DT_F32:
        return JPEGLI_TYPE_FLOAT;
    default:
        return JPEGLI_TYPE_UINT8;
    }
}

/* Reads one channel of one pixel as a normalized float in [0, 1]. */
float sample_channel(const void *pixels, int datatype, size_t index)
{
    switch (datatype) {
    case JIXELLI_DT_U16: {
        const auto *p = static_cast<const uint16_t *>(pixels);
        return static_cast<float>(p[index]) * (1.0f / 65535.0f);
    }
    case JIXELLI_DT_F32: {
        const auto *p = static_cast<const float *>(pixels);
        return p[index];
    }
    default: {
        const auto *p = static_cast<const uint8_t *>(pixels);
        return static_cast<float>(p[index]) * (1.0f / 255.0f);
    }
    }
}

/*
 * cjpegli's warm-pixel heuristic: Cb coefficients round to zero earlier than
 * Cr in warm yellow detail, which desaturates it. Sample the image on a
 * coarse grid and derive a correction factor in [0, 1].
 */
float auto_color_shift_correction(const void *pixels, const jixelli_jpeg_config *config,
                                  int components)
{
    if (components < 3) {
        return 0.0f;
    }
    const size_t width = static_cast<size_t>(config->width);
    const size_t height = static_cast<size_t>(config->height);
    const size_t stride_x = std::max<size_t>(1, width / 128);
    const size_t stride_y = std::max<size_t>(1, height / 128);
    float warm_pixels = 0.0f;
    float total_pixels = 0.0f;
    for (size_t y = 0; y < height; y += stride_y) {
        for (size_t x = 0; x < width; x += stride_x) {
            const size_t base = (y * width + x) * static_cast<size_t>(components);
            const float r = sample_channel(pixels, config->datatype, base + 0);
            const float g = sample_channel(pixels, config->datatype, base + 1);
            const float b = sample_channel(pixels, config->datatype, base + 2);
            if (r > g && g > b && r < 0.8f && r > 0.2f && (r - g) > 0.05f) {
                warm_pixels += 1.0f;
            }
            total_pixels += 1.0f;
        }
    }
    if (total_pixels <= 0.0f) {
        return 0.0f;
    }
    return std::min(1.0f, (warm_pixels / total_pixels) * 10.0f);
}

/* Extracts the CICP transfer function from an ICC profile's 'cicp' tag. */
bool find_cicp_tag(const unsigned char *icc, size_t len, size_t *offset, size_t *length,
                   unsigned char *tag, size_t *pos)
{
    if (len < 132) {
        return false;
    }
    const uint32_t tag_count = load_be32(&icc[128]);
    if (tag_count > (len - 132) / 12) {
        return false;
    }
    for (uint32_t i = 0; i < tag_count; ++i) {
        const unsigned char *entry = &icc[132 + 12 * i];
        if (std::memcmp(entry, kCicpTagSignature, 4) == 0) {
            *offset = load_be32(entry + 4);
            *length = load_be32(entry + 8);
        }
    }
    if (*length < kCicpTagSize) {
        return false;
    }
    if (*offset < len) {
        const size_t n = std::min(len - *offset, kCicpTagSize - *pos);
        std::memcpy(&tag[*pos], &icc[*offset], n);
        *pos += n;
        *offset = 0;
    }
    return true;
}

int cicp_transfer_function_from_icc(const unsigned char *icc, size_t len)
{
    size_t offset = 0;
    size_t length = 0;
    size_t pos = 0;
    unsigned char tag[kCicpTagSize] = {};
    if (!find_cicp_tag(icc, len, &offset, &length, tag, &pos)) {
        return kUnknownTransferFunction;
    }
    if (pos >= kCicpTagSize && std::memcmp(tag, kCicpTagSignature, 4) == 0) {
        return static_cast<int>(tag[9]);
    }
    return kUnknownTransferFunction;
}

/* Writes raw concatenated APPn segments (0xFF marker + 2-byte length). */
bool write_app_markers(j_compress_ptr cinfo, const unsigned char *data, size_t len)
{
    size_t pos = 0;
    while (pos < len) {
        if (pos + 4 > len) {
            return false;
        }
        const unsigned char marker = data[pos + 1];
        const size_t marker_len = (static_cast<size_t>(data[pos + 2]) << 8) + data[pos + 3] + 2;
        if (data[pos] != 0xff || marker < 0xe0 || marker > 0xef) {
            return false;
        }
        if (marker_len <= 4 || pos + marker_len > len) {
            return false;
        }
        jpegli_write_marker(cinfo, marker, &data[pos + 4],
                            static_cast<unsigned int>(marker_len - 4));
        pos += marker_len;
    }
    return true;
}

void reset_sampling_factors(j_compress_ptr cinfo)
{
    for (int c = 0; c < cinfo->num_components; ++c) {
        cinfo->comp_info[c].h_samp_factor = 1;
        cinfo->comp_info[c].v_samp_factor = 1;
    }
}

void recompute_max_sampling(j_compress_ptr cinfo)
{
    int max_h = 1;
    int max_v = 1;
    for (int c = 0; c < cinfo->num_components; ++c) {
        max_h = std::max(max_h, static_cast<int>(cinfo->comp_info[c].h_samp_factor));
        max_v = std::max(max_v, static_cast<int>(cinfo->comp_info[c].v_samp_factor));
    }
    cinfo->max_h_samp_factor = max_h;
    cinfo->max_v_samp_factor = max_v;
}

/*
 * jpegli-redux allocates jpeg_comp_master without running a constructor, so
 * chroma_subsampling_set_by_cli holds whatever the allocator left behind and
 * jpegli's own distance heuristic silently skips 4:2:0 whenever that byte is
 * non-zero. Reapply the documented rule here so the automatic choice is
 * deterministic: medium distances and up use 4:2:0.
 */
void apply_auto_subsampling(j_compress_ptr cinfo, float distance)
{
    if (!std::isfinite(distance) || distance < 1.9f) {
        return;
    }
    if (cinfo->num_components < 3) {
        return;
    }
    if (cinfo->jpeg_color_space == JCS_RGB || cinfo->jpeg_color_space == JCS_GRAYSCALE) {
        return;
    }
    reset_sampling_factors(cinfo);
    cinfo->comp_info[0].h_samp_factor = 2;
    cinfo->comp_info[0].v_samp_factor = 2;
    if (cinfo->jpeg_color_space == JCS_YCCK && cinfo->num_components == 4) {
        cinfo->comp_info[3].h_samp_factor = 2;
        cinfo->comp_info[3].v_samp_factor = 2;
    }
    recompute_max_sampling(cinfo);
}

/*
 * Applies an explicit chroma subsampling choice after jpegli's own distance
 * heuristics have run, so an explicit value always wins. RGB output has no
 * chroma planes and must stay at 1x1.
 */
void apply_explicit_subsampling(j_compress_ptr cinfo, int subsampling, float distance)
{
    if (subsampling == JIXELLI_SS_AUTO) {
        apply_auto_subsampling(cinfo, distance);
        return;
    }
    reset_sampling_factors(cinfo);
    if (subsampling != JIXELLI_SS_444 && cinfo->num_components >= 3) {
        int h = 1;
        int v = 1;
        if (subsampling == JIXELLI_SS_420) {
            h = 2;
            v = 2;
        }
        else if (subsampling == JIXELLI_SS_422) {
            h = 2;
        }
        else if (subsampling == JIXELLI_SS_440) {
            v = 2;
        }
        cinfo->comp_info[0].h_samp_factor = h;
        cinfo->comp_info[0].v_samp_factor = v;
        if (cinfo->jpeg_color_space == JCS_YCCK && cinfo->num_components == 4) {
            cinfo->comp_info[3].h_samp_factor = h;
            cinfo->comp_info[3].v_samp_factor = v;
        }
    }
    recompute_max_sampling(cinfo);
    if (cinfo->jpeg_color_space == JCS_RGB) {
        reset_sampling_factors(cinfo);
        recompute_max_sampling(cinfo);
    }
}

} // namespace

extern "C" jixelli_jpeg_result jixelli_jpeg_encode(const void *pixels,
                                                   const jixelli_jpeg_config *config)
{
    jixelli_jpeg_result result;
    result.data = nullptr;
    result.size = 0;
    result.success = JIXELLI_ERROR;
    result.error_code = 0;
    std::memset(result.error_message, 0, JIXELLI_JPEG_ERR_MSG_LEN);

    if (pixels == nullptr || config == nullptr) {
        fail(&result, JIXELLI_ERR_BAD_INPUT, "Invalid input, got nullptr");
        return result;
    }
    if (config->width <= 0 || config->height <= 0) {
        fail(&result, JIXELLI_ERR_BAD_INPUT, "Image dimensions must be non-zero");
        return result;
    }
    if (config->width > 65500 || config->height > 65500) {
        fail(&result, JIXELLI_ERR_BAD_INPUT, "Image dimensions must not exceed 65500");
        return result;
    }
    if (config->datatype != JIXELLI_DT_U8 && config->datatype != JIXELLI_DT_U16 &&
        config->datatype != JIXELLI_DT_F32)
    {
        fail(&result, JIXELLI_ERR_BAD_INPUT, "Unsupported input data type");
        return result;
    }

    const J_COLOR_SPACE colorspace = to_jpeg_colorspace(config->colorspace);
    if (colorspace == JCS_UNKNOWN) {
        fail(&result, JIXELLI_ERR_BAD_COLORSPACE, "Unsupported colorspace");
        return result;
    }
    const int components = input_components(colorspace);
    if (components == 0) {
        fail(&result, JIXELLI_ERR_BAD_COLORSPACE, "Unsupported colorspace");
        return result;
    }
    if (config->rgb_colorspace) {
        if (colorspace == JCS_GRAYSCALE || colorspace == JCS_CMYK || colorspace == JCS_YCCK) {
            fail(&result, JIXELLI_ERR_BAD_COLORSPACE,
                 "RGB output requires a 3 or 4 channel RGB input");
            return result;
        }
    }
    if (config->x_dpi > 65535 || config->y_dpi > 65535) {
        fail(&result, JIXELLI_ERR_BAD_DPI, "DPI values cannot exceed 65535");
        return result;
    }
    if (config->x_dpi < 0 || config->y_dpi < 0) {
        fail(&result, JIXELLI_ERR_BAD_DPI, "DPI values must be non-negative");
        return result;
    }
    if ((config->icc_len > 0 && config->icc == nullptr) ||
        (config->app_markers_len > 0 && config->app_markers == nullptr))
    {
        fail(&result, JIXELLI_ERR_BAD_INPUT, "Metadata pointer is null");
        return result;
    }
    if (config->icc_len > 0xffffffffull) {
        fail(&result, JIXELLI_ERR_BAD_INPUT, "ICC profile is too large");
        return result;
    }

    int quality = config->quality;
    if (quality < 1 || quality > 100) {
        quality = 0;
    }
    float distance = config->distance;
    if (!std::isfinite(distance) || distance < 0.0f) {
        distance = -1.0f;
    }
    if (quality == 0 && distance < 0.0f && !(config->psnr_target > 0.0f)) {
        quality = kDefaultQuality;
        distance = kDefaultDistance;
    }

    int progressive_level = config->progressive_level;
    if (progressive_level < 0 || progressive_level > 2) {
        progressive_level = kDefaultProgressiveLevel;
    }
    int smoothing_factor = config->smoothing_factor;
    if (smoothing_factor < 0 || smoothing_factor > 100) {
        smoothing_factor = 0;
    }

    /* Everything below must survive longjmp, hence volatile. */
    unsigned char *volatile outbuffer = nullptr;
    unsigned long volatile outsize = 0;
    struct jpeg_compress_struct cinfo;
    JixelliErrorManager jerr;
    std::memset(&cinfo, 0, sizeof(cinfo));
    std::memset(&jerr, 0, sizeof(jerr));

    cinfo.err = jpegli_std_error(&jerr.pub);
    jerr.pub.error_exit = jixelli_error_exit;

    if (setjmp(jerr.jump_buffer)) {
        result.success = JIXELLI_ERROR;
        result.error_code = jerr.pub.msg_code;
        strcopy(result.error_message,
                jerr.last_error_msg[0] != '\0' ? jerr.last_error_msg : "jpegli encoding failed");
        jpegli_destroy_compress(&cinfo);
        if (outbuffer != nullptr) {
            std::free(outbuffer);
        }
        return result;
    }

    jpegli_create_compress(&cinfo);
    jpegli_mem_dest(&cinfo, const_cast<unsigned char **>(&outbuffer),
                    const_cast<unsigned long *>(&outsize));

    cinfo.image_width = static_cast<JDIMENSION>(config->width);
    cinfo.image_height = static_cast<JDIMENSION>(config->height);
    cinfo.input_components = components;
    cinfo.in_color_space = colorspace;

    jpegli_set_input_format(&cinfo, to_jpegli_datatype(config->datatype), JPEGLI_NATIVE_ENDIAN);
    if (config->std_quant) {
        jpegli_use_standard_quant_tables(&cinfo);
    }
    {
        int transfer = config->cicp_transfer_function;
        if (transfer < 0) {
            transfer = (config->icc_len > 0)
                           ? cicp_transfer_function_from_icc(config->icc,
                                                             static_cast<size_t>(config->icc_len))
                           : kUnknownTransferFunction;
        }
        jpegli_set_cicp_transfer_function(&cinfo, transfer);
    }
    jpegli_set_defaults(&cinfo);
    if (config->rgb_colorspace) {
        jpegli_set_colorspace(&cinfo, JCS_RGB);
    }

    if (config->aq_mode >= 0) {
        jpegli_set_adaptive_quantization_mode(&cinfo, config->aq_mode);
    }
    if (config->visual_energy_correction >= 0) {
        jpegli_enable_visual_energy_correction(&cinfo,
                                               config->visual_energy_correction ? TRUE : FALSE);
    }
    if (config->energy_based_rdoq >= 0) {
        jpegli_enable_energy_based_rdoq(&cinfo, config->energy_based_rdoq ? TRUE : FALSE);
    }
    jpegli_enable_wasserstein_quant(&cinfo, config->wasserstein_quant ? TRUE : FALSE);
    if (config->aq_scale >= 0.0f) {
        jpegli_set_adaptive_quantization_scale(&cinfo, config->aq_scale);
    }
    if (config->sharp_yuv) {
        jpegli_set_sharp_yuv(&cinfo, TRUE);
    }

    {
        float correction = config->color_shift_correction;
        if (!std::isfinite(correction) || correction < 0.0f) {
            correction = auto_color_shift_correction(pixels, config, components);
        }
        else {
            correction = std::min(1.0f, std::max(0.0f, correction));
        }
        jpegli_set_color_shift_correction(&cinfo, correction);
    }

    if (config->psnr_target > 0.0f) {
        const float tolerance = config->psnr_tolerance > 0.0f ? config->psnr_tolerance : 0.01f;
        const float min_distance =
            config->psnr_min_distance > 0.0f ? config->psnr_min_distance : 0.1f;
        const float max_distance =
            config->psnr_max_distance > 0.0f ? config->psnr_max_distance : 25.0f;
        jpegli_set_psnr(&cinfo, config->psnr_target, tolerance, min_distance, max_distance);
    }
    else if (quality > 0) {
        jpegli_set_distance(&cinfo, jpegli_quality_to_distance(quality), TRUE);
    }
    else {
        jpegli_set_distance(&cinfo, distance, TRUE);
    }

    const float heuristic_distance = quality > 0 ? jpegli_quality_to_distance(quality) : distance;
    apply_explicit_subsampling(&cinfo, config->subsampling, heuristic_distance);

    jpegli_set_progressive_level(&cinfo, progressive_level);
    cinfo.optimize_coding = config->optimize_coding ? TRUE : FALSE;
    cinfo.smoothing_factor = static_cast<int>(smoothing_factor);
    cinfo.restart_interval =
        config->restart_interval > 0 ? static_cast<unsigned int>(config->restart_interval) : 0;

    if (config->app_markers_len > 0) {
        /* Like cjpegli: the caller owns the complete set of APP segments. */
        cinfo.write_JFIF_header = FALSE;
        cinfo.write_Adobe_marker = FALSE;
    }
    else {
        if (config->write_jfif >= 0) {
            cinfo.write_JFIF_header = config->write_jfif ? TRUE : FALSE;
        }
        if (config->write_adobe >= 0) {
            cinfo.write_Adobe_marker = config->write_adobe ? TRUE : FALSE;
        }
    }
    if (config->density_unit >= 0 && config->density_unit <= 2) {
        cinfo.density_unit = static_cast<UINT8>(config->density_unit);
    }
    if (config->x_dpi > 0) {
        cinfo.X_density = static_cast<UINT16>(config->x_dpi);
    }
    if (config->y_dpi > 0) {
        cinfo.Y_density = static_cast<UINT16>(config->y_dpi);
    }

    jpegli_start_compress(&cinfo, TRUE);

    if (config->icc_len > 0) {
        jpegli_write_icc_profile(&cinfo, config->icc, static_cast<unsigned int>(config->icc_len));
    }
    if (config->app_markers_len > 0) {
        if (!write_app_markers(&cinfo, config->app_markers,
                               static_cast<size_t>(config->app_markers_len)))
        {
            jpegli_destroy_compress(&cinfo);
            if (outbuffer != nullptr) {
                std::free(outbuffer);
            }
            fail(&result, JIXELLI_ERR_BAD_INPUT, "Invalid APP marker segments");
            return result;
        }
    }

    const size_t sample_size = bytes_per_sample(config->datatype);
    const size_t row_bytes =
        static_cast<size_t>(config->width) * static_cast<size_t>(components) * sample_size;
    const auto *base = static_cast<const unsigned char *>(pixels);
    while (cinfo.next_scanline < cinfo.image_height) {
        const unsigned char *row = base + static_cast<size_t>(cinfo.next_scanline) * row_bytes;
        JSAMPROW row_pointer[1];
        row_pointer[0] = const_cast<JSAMPROW>(reinterpret_cast<const JSAMPLE *>(row));
        jpegli_write_scanlines(&cinfo, row_pointer, 1);
    }

    jpegli_finish_compress(&cinfo);
    jpegli_destroy_compress(&cinfo);

    result.success = JIXELLI_SUCCESS;
    result.data = const_cast<unsigned char *>(outbuffer);
    result.size = static_cast<size_t>(outsize);
    result.error_code = 0;
    return result;
}

extern "C" void jixelli_jpeg_free_result(jixelli_jpeg_result result)
{
    if (result.data != nullptr) {
        std::free(result.data);
    }
}

extern "C" float jixelli_jpeg_quality_to_distance(int quality)
{
    int clamped = quality;
    if (clamped < 1) {
        clamped = 1;
    }
    else if (clamped > 100) {
        clamped = 100;
    }
    return jpegli_quality_to_distance(clamped);
}

extern "C" void jixelli_jpeg_get_version(jixelli_jpeg_version *out_version)
{
    if (out_version == nullptr) {
        return;
    }
    /* Keep in sync with lib/CMakeLists.txt (JPEGLI_MAJOR/MINOR/PATCH_VERSION). */
    out_version->major = 0;
    out_version->minor = 1;
    out_version->patch = 0;
    out_version->libjpeg_version = JPEG_LIB_VERSION;
}
