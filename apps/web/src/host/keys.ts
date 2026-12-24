/**
 * Query keys for host data. Every key starts with the resource name, so
 * one invalidation covers a resource and everything under it:
 *
 *   hostKeys.list("sessions", { project })  -> ["sessions", "list", { project }]
 *   hostKeys.detail("sessions", id)          -> ["sessions", "detail", id]
 *
 * Live events (#741) invalidate or patch by these same keys.
 */
export const hostKeys = {
  handshake: ["host", "handshake"] as const,
  all: (resource: string) => [resource] as const,
  list: (resource: string, params?: Record<string, unknown>) =>
    params ? ([resource, "list", params] as const) : ([resource, "list"] as const),
  detail: (resource: string, id: string) => [resource, "detail", id] as const,
};
