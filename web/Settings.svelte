<script lang="ts">
  import LookPrefs from "../src/LookPrefs.svelte";
  import Profiles from "../src/Profiles.svelte";
  import Sheet from "../src/Sheet.svelte";
  import AppPrefs from "./AppPrefs.svelte";
  import DataPrefs from "./DataPrefs.svelte";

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
