#ifndef EA_EFFECT_H
#define EA_EFFECT_H
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#define EA_ABI_MAJOR 1u
#define EA_ABI_MINOR 0u
#define EA_MAX_MESSAGE_SIZE 1048576u

typedef struct ea_context ea_context_t;
typedef struct ea_state ea_state_t;
typedef struct ea_transition ea_transition_t;
typedef struct ea_client ea_client_t;
typedef struct { uint64_t id, generation; } ea_object_ref_t;
typedef struct { uint64_t id, generation; } ea_resource_ref_t;
typedef struct { uint64_t id, generation; } ea_edge_ref_t;
typedef struct { uint64_t id, generation; } ea_control_id_t;
typedef struct { ea_object_ref_t scope; uint64_t serial; } ea_request_key_t;
typedef uint32_t ea_request_mode_t;
enum { EA_AUTH_SELF = 0, EA_AUTH_DELEGATED = 1 };
typedef uint32_t ea_policy_result_t;
enum { Pass, Reject, Error, PolicyLimitExceeded };
typedef uint32_t ea_api_status_t;
enum {
    Ok, EA_API_NOT_FOUND, EA_API_INVALID, EA_API_OUT_OF_RANGE,
    EA_API_ERROR, ApiLimitExceeded, EA_API_UNRESOLVED_RESOURCE
};
typedef uint32_t ea_call_status_t;
enum { EA_CALL_RESPONSE, EA_CALL_NO_RESULT };
typedef uint32_t ea_operation_phase_t;
enum { EA_OP_NOT_ISSUED, EA_OP_IN_PROGRESS, EA_OP_COMPLETED, EA_OP_ISSUED_UNKNOWN };
typedef uint32_t ea_operation_outcome_t;
enum { EA_OP_OUTCOME_NONE, EA_OP_OUTCOME_SUCCESS, EA_OP_OUTCOME_FAILURE };
typedef uint32_t ea_operation_reason_t;
enum {
    EA_OP_REASON_NONE, EA_OP_REASON_DENIED, EA_OP_REASON_INVALID, EA_OP_REASON_CONFLICT,
    EA_OP_REASON_EVALUATION_ERROR, EA_OP_REASON_EVALUATION_LIMIT, EA_OP_REASON_DEVICE_FAILURE,
    EA_OP_REASON_RESULT_UNAVAILABLE, EA_OP_REASON_RESOURCE_LIMIT, EA_OP_REASON_EXPIRED,
    EA_OP_REASON_UNSUPPORTED, EA_OP_REASON_KEY_CONFLICT, EA_OP_REASON_SCOPE_CLOSED
};
typedef uint32_t ea_control_phase_t;
enum { EA_CONTROL_BLOCKED, EA_CONTROL_DRAINING, EA_CONTROL_STOPPED, EA_CONTROL_QUARANTINED };
typedef struct {
    ea_request_key_t request_key;
    ea_operation_phase_t phase;
    ea_operation_outcome_t outcome;
    ea_operation_reason_t reason;
    bool has_value;
} ea_operation_result_t;
typedef struct { ea_control_id_t control_id; ea_control_phase_t phase; } ea_control_result_t;
typedef struct {
    ea_request_key_t key;
    ea_request_mode_t mode;
    ea_object_ref_t principal;
    ea_object_ref_t authority;
    ea_object_ref_t delegation;
    ea_object_ref_t recipient;
} ea_request_options_t;

static inline bool ea_object_ref_equal(ea_object_ref_t a, ea_object_ref_t b)
{
    return a.id == b.id && a.generation == b.generation;
}

ea_object_ref_t ea_context_subject(const ea_context_t *);
ea_request_mode_t ea_context_mode(const ea_context_t *);
ea_request_key_t ea_context_request_key(const ea_context_t *);
const ea_state_t *ea_context_before(const ea_context_t *);
const ea_state_t *ea_context_after(const ea_context_t *);
ea_policy_result_t ea_authority_check(const ea_context_t *, ea_object_ref_t, uint64_t);
ea_client_t *ea_client_current(void);
ea_call_status_t ea_client_status(ea_client_t *, ea_request_key_t, ea_operation_result_t *);
ea_call_status_t ea_client_ack(ea_client_t *, ea_object_ref_t, uint64_t, bool *);
ea_call_status_t ea_control_stop(ea_client_t *, ea_object_ref_t, ea_control_result_t *);
ea_call_status_t ea_control_status(ea_client_t *, ea_control_id_t, ea_control_result_t *);

/* The platform owns channel authentication, frame sequencing and reply
 * validation. For STATUS it must match operation and version to the stored
 * request. A returned value borrows the client until its next exchange. */
ea_call_status_t ea_client_exchange_operation(
    ea_client_t *, uint16_t kind, const char *operation, uint32_t version,
    ea_request_key_t key, const uint8_t *payload, size_t payload_size,
    ea_operation_result_t *, const uint8_t **value, size_t *value_size);

typedef struct { uint8_t *next; size_t remaining; } ea_cbor_writer;
typedef struct { const uint8_t *next; size_t remaining; } ea_cbor_reader;

static inline bool ea_cbor_put_byte(ea_cbor_writer *out, uint8_t byte)
{
    if (out->remaining == 0)
        return false;
    *out->next++ = byte;
    --out->remaining;
    return true;
}

static inline bool ea_cbor_put(ea_cbor_writer *out, uint8_t major, uint64_t value)
{
    if (value < 24)
        return ea_cbor_put_byte(out, (uint8_t)((major << 5) | value));
    unsigned width = value <= UINT8_MAX ? 1 : value <= UINT16_MAX ? 2 : value <= UINT32_MAX ? 4 : 8;
    uint8_t info = width == 1 ? 24 : width == 2 ? 25 : width == 4 ? 26 : 27;
    if (!ea_cbor_put_byte(out, (uint8_t)((major << 5) | info)))
        return false;
    while (width != 0) {
        --width;
        if (!ea_cbor_put_byte(out, (uint8_t)(value >> (8 * width))))
            return false;
    }
    return true;
}

static inline bool ea_cbor_get(ea_cbor_reader *in, uint8_t major, uint64_t *value)
{
    if (in->remaining == 0 || (*in->next >> 5) != major)
        return false;
    uint8_t info = *in->next++ & 31u;
    --in->remaining;
    if (info < 24) {
        *value = info;
        return true;
    }
    if (info > 27)
        return false;
    unsigned width = 1u << (info - 24);
    if (in->remaining < width)
        return false;
    uint64_t number = 0;
    for (unsigned i = 0; i < width; ++i)
        number = (number << 8) | *in->next++;
    in->remaining -= width;
    uint64_t minimum = width == 1 ? 24 : width == 2 ? 0x100u :
                       width == 4 ? UINT64_C(0x10000) : UINT64_C(0x100000000);
    if (number < minimum)
        return false;
    *value = number;
    return true;
}

static inline bool ea_cbor_put_text(ea_cbor_writer *out, const char *name, size_t length)
{
    if (!ea_cbor_put(out, 3, length))
        return false;
    for (size_t i = 0; i < length; ++i)
        if (!ea_cbor_put_byte(out, (uint8_t)name[i]))
            return false;
    return true;
}

static inline bool ea_cbor_get_array(ea_cbor_reader *in, uint64_t expected)
{
    uint64_t count;
    return ea_cbor_get(in, 4, &count) && count == expected;
}

static inline bool ea_cbor_put_int(ea_cbor_writer *out, int64_t value)
{
    if (value >= 0)
        return ea_cbor_put(out, 0, (uint64_t)value);
    return ea_cbor_put(out, 1, (uint64_t)(-(value + 1)));
}

static inline bool ea_cbor_get_int(ea_cbor_reader *in, int64_t *value)
{
    if (in->remaining == 0)
        return false;
    uint8_t major = *in->next >> 5;
    uint64_t number;
    if (major > 1 || !ea_cbor_get(in, major, &number) || number > INT64_MAX)
        return false;
    *value = major == 0 ? (int64_t)number : -1 - (int64_t)number;
    return true;
}

static inline bool ea_cbor_get_bool(ea_cbor_reader *in, bool *value)
{
    if (in->remaining == 0 || (*in->next != 0xf4 && *in->next != 0xf5))
        return false;
    *value = *in->next++ == 0xf5;
    --in->remaining;
    return true;
}

static inline bool ea_cbor_put_ref(ea_cbor_writer *out, ea_object_ref_t value)
{
    return value.id && value.generation && ea_cbor_put(out, 4, 2) &&
           ea_cbor_put(out, 0, value.id) && ea_cbor_put(out, 0, value.generation);
}

static inline bool ea_cbor_get_ref(ea_cbor_reader *in, ea_object_ref_t *value)
{
    return ea_cbor_get_array(in, 2) && ea_cbor_get(in, 0, &value->id) &&
           ea_cbor_get(in, 0, &value->generation) && value->id && value->generation;
}

static inline bool ea_cbor_put_key(ea_cbor_writer *out, ea_request_key_t key)
{
    return key.serial && ea_cbor_put_ref(out, key.scope) && ea_cbor_put(out, 0, key.serial);
}

static inline bool ea_cbor_put_submission(
    ea_cbor_writer *out, const ea_request_options_t *options,
    const char *operation, size_t operation_len, uint32_t modes)
{
    bool delegated = options->mode == EA_AUTH_DELEGATED;
    if (options->mode > EA_AUTH_DELEGATED || !(modes & (1u << options->mode)))
        return false;
    if (!delegated && (options->delegation.id || options->delegation.generation))
        return false;
    return ea_cbor_put(out, 4, 10) && ea_cbor_put_key(out, options->key) &&
           ea_cbor_put(out, 0, options->mode) && ea_cbor_put_text(out, operation, operation_len) &&
           ea_cbor_put(out, 0, 1) && ea_cbor_put_ref(out, options->principal) &&
           ea_cbor_put_ref(out, options->authority) &&
           (delegated ? ea_cbor_put_ref(out, options->delegation) : ea_cbor_put_byte(out, 0xf6)) &&
           ea_cbor_put_ref(out, options->recipient);
}
#endif
