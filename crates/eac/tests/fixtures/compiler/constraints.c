#include <effect.h>

ea_policy_result_t ea_example_Operations_record_limit_constraint(
    const ea_context_t *ctx)
{
    uint64_t count = 0u;
    ea_api_status_t status = ea_example_Record_count(ea_context_before(ctx), &count);
    if (status != Ok)
        return Error;
    if (count > 7u)
        return Reject;
    return Pass;
}

ea_policy_result_t ea_example_Operations_bounded_count_invariant(
    const ea_state_t *state)
{
    uint64_t count = 0u;
    if (ea_example_Record_count(state, &count) != Ok)
        return Error;
    if (count > 9u)
        return Reject;
    return Pass;
}
