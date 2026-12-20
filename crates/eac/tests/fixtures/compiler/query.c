#include <effect.h>

ea_policy_result_t ea_measurement_Queries_report_authorize(
    const ea_context_t *ctx, const ea_measurement_Request_t *request)
{
    if (!request->enabled)
        return Reject;
    return Pass;
}

ea_policy_result_t ea_measurement_Queries_report_query(
    const ea_context_t *ctx, const ea_measurement_Request_t *request,
    ea_measurement_Report_t *out)
{
    uint64_t count = 0u;
    if (ea_measurement_Sample_count(ea_context_before(ctx), &count) != Ok)
        return Error;
    if (!request->enabled)
        return Reject;
    if (count > request->threshold) {
        out->reading.high = true;
        out->accepted = false;
    } else {
        out->reading.high = false;
        out->accepted = true;
    }
    out->reading.amount = count;
    return Pass;
}

ea_policy_result_t ea_measurement_Queries_threshold_authorize(
    const ea_context_t *ctx, const ea_measurement_Request_t *request)
{
    return Pass;
}

ea_policy_result_t ea_measurement_Queries_threshold_query(
    const ea_context_t *ctx, const ea_measurement_Request_t *request,
    uint64_t *value)
{
    *value = request->threshold;
    return Pass;
}
