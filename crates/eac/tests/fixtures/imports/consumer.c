#include <effect.h>

ea_policy_result_t ea_consumer_Results_decide_authorize(
    const ea_context_t *ctx, const ea_contract_Request_t *request)
{
    if (request->limit.maximum == 0u)
        return Reject;
    return Pass;
}

ea_policy_result_t ea_consumer_Results_decide_query(
    const ea_context_t *ctx, const ea_contract_Request_t *request,
    ea_contract_Decision_t *out)
{
    out->accepted = request->actual <= request->limit.maximum;
    out->observed = request->actual;
    return Pass;
}
