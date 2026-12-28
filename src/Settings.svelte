<script lang="ts">
  import AppPrefs from "./AppPrefs.svelte";
  import DataPrefs from "./DataPrefs.svelte";
  import LookPrefs from "./LookPrefs.svelte";
  import Profiles from "./Profiles.svelte";
  import Sheet from "./Sheet.svelte";

  let { waiting, close }: { waiting: boolean; close: () => void } = $props();
  let tab = $state<"timer" | "app" | "look" | "data">("timer");
</script>

<Sheet label="Settings" tabs={{ timer: "Timer", app: "App", look: "Look", data: "Data" }} bind:tab {close}>
  {#if tab === "app"}
    <AppPrefs />
  {:else if tab === "look"}
    <LookPrefs />
  {:else if tab === "data"}
    <DataPrefs />
  {:else}
    <Profiles {waiting} />
  {/if}
</Sheet>
