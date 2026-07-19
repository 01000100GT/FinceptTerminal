<script setup lang="ts">
defineProps<{
  layout: number[]
}>()
</script>

<template>
  <div class="pane-container">
    <div
      v-for="(size, i) in layout"
      :key="i"
      class="pane"
      :style="{ flex: size }"
    >
      <slot :name="'pane-' + i" />
    </div>
  </div>
</template>

<style scoped>
.pane-container {
  display: flex;
  height: 100%;
  gap: 1px;
  background: var(--color-border);
}
.pane {
  background: var(--color-bg-primary);
  overflow: hidden;
}
</style>
