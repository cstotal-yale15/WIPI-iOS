#ifndef WIPI_DEBUG_ZIP_BRIDGE_H
#define WIPI_DEBUG_ZIP_BRIDGE_H
#include <zlib.h>
#include <stdint.h>
#include <stddef.h>

// ZIP method 8 uses raw DEFLATE, not the zlib wrapper. compress2 produces a
// two-byte RFC1950 header and four-byte Adler32 trailer; the Swift writer
// removes those six bytes and stores the separately calculated CRC32.
static inline size_t wipi_zip_bound(size_t size) {
    return (size_t)compressBound((uLong)size);
}
static inline int wipi_zip_compress(const uint8_t *input, size_t size,
                                   uint8_t *output, size_t *capacity, uint32_t *crc) {
    const uint8_t empty = 0;
    if (!input) input = &empty;
    uLongf count = (uLongf)*capacity;
    int status = compress2(output, &count, input, (uLong)size, Z_DEFAULT_COMPRESSION);
    if (status == Z_OK) {
        *capacity = (size_t)count;
        *crc = (uint32_t)crc32(0L, input, (uInt)size);
    }
    return status;
}
#endif
