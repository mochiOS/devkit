#include <effect.h>

ea_policy_result_t ea_example_Operations_consider_authorize(
    const ea_context_t *ctx, const ea_example_Request_t *request)
{
    if (!request->enabled || request->level > 4u)
        return EA_POLICY_REJECT;
    if (ea_context_mode(ctx) == EA_AUTH_DELEGATED && request->level > 2u)
        return EA_POLICY_REJECT;
    return EA_POLICY_PASS;
}

ea_policy_result_t ea_example_Operations_consider_transition(
    const ea_context_t *ctx, const ea_example_Request_t *request,
    ea_transition_t *transition)
{
    uint32_t level = request->level;
    uint32_t step = 0u;
    while (step < level && step < 2u)
        step = step + 1u;
    if (step < level)
        return EA_POLICY_REJECT;
    return EA_POLICY_PASS;
}

ea_policy_result_t ea_example_Operations_valid_level_constraint(
    const ea_context_t *ctx, const ea_example_Request_t *request)
{
    if (request->level != 0u)
        return EA_POLICY_PASS;
    else
        return EA_POLICY_REJECT;
}
