#include <effect.h>

ea_policy_result_t ea_inventory_Operations_revise_authorize(
    const ea_context_t *ctx, const ea_inventory_Request_t *request)
{
    if (request->flags > 5u)
        return Reject;
    return Pass;
}

ea_policy_result_t ea_inventory_Operations_revise_transition(
    const ea_context_t *ctx, const ea_inventory_Request_t *request,
    ea_transition_t *transition)
{
    const ea_inventory_ItemRef_t ref = request->target;
    const ea_inventory_Item_t replacement = {
        request->value, {request->active, request->flags}
    };
    if (ea_inventory_Item_update(transition, ref, &replacement) != Ok)
        return Error;
    return Pass;
}

ea_policy_result_t ea_inventory_Operations_retire_authorize(
    const ea_context_t *ctx, const ea_inventory_Request_t *request)
{
    if (request->active)
        return Reject;
    return Pass;
}

ea_policy_result_t ea_inventory_Operations_retire_transition(
    const ea_context_t *ctx, const ea_inventory_Request_t *request,
    ea_transition_t *transition)
{
    if (ea_inventory_Item_destroy(transition, request->target) != Ok)
        return Error;
    return Pass;
}
