<script lang="ts" generics="Props extends Record<string, unknown>">
  import { Toaster } from "@org/components/primitives/toaster";
  import ThemeProvider from "@org/components/providers/theme-provider.svelte";
  import type * as AtomRegistry from "effect/reactivity/AtomRegistry";
  import { type Component, untrack } from "svelte";

  import NotificationBridge from "@/services/atom/notification-bridge.svelte";
  import { provideRegistry } from "@/services/bridge/registry-context";

  const {
    props,
    registry,
    view,
  }: {
    readonly registry: AtomRegistry.AtomRegistry;
    readonly view: Component<Props>;
    readonly props: Props;
  } = $props();

  provideRegistry({ registry: untrack(() => registry) });

  const View = untrack(() => view);
</script>

<ThemeProvider>
  <View {...props} />
  <NotificationBridge />
  <Toaster />
</ThemeProvider>
