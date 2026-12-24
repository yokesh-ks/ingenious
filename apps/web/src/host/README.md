# Host data

Every read and write to the host goes through TanStack Query on the
`HostClient` from `useHost()`. Views never call `fetch` themselves.

- **Reads:** `useQuery({ queryKey: hostKeys.list("sessions"), queryFn: () => host.get(...) })`.
  Put each resource's hooks next to its feature (`src/features/<domain>/api.ts`).
- **Writes:** `useMutation`, then `queryClient.invalidateQueries({ queryKey: hostKeys.all("sessions") })`
  or set the cache with the host's answer. Use an optimistic update only when the
  change is cheap to undo, and roll it back in `onError`.
- **Keys:** `hostKeys` (resource first) so one invalidation reaches every list and
  detail of a resource. Live events patch the cache with the same keys (#741).
- **Cache:** 30 seconds fresh, two retries for reads unless the host's answer was
  final (4xx or a version mismatch), no retries for writes (`query-client.ts`).
- **Errors:** `HostError` carries the status and the host's stable `code`.
- **Tests:** `src/test/fake-host.ts` answers routes like `"GET /api/sessions"`.
