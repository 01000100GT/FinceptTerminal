<script setup lang="ts">
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'

const greeting = ref('')
const symbol = ref('')

async function greet() {
  greeting.value = await invoke('greet', { name: symbol.value || 'Trader' })
}
</script>

<template>
  <div class="markets-screen">
    <div class="header-bar">
      <input
        v-model="symbol"
        placeholder="Search symbol (e.g. AAPL)..."
        class="search-input"
        @keyup.enter="greet"
      />
      <button class="btn-primary" @click="greet">
        Search
      </button>
    </div>
    <div class="content">
      <p v-if="greeting" class="greeting">{{ greeting }}</p>
      <p v-else class="hint">Enter a symbol and press Enter to test the backend connection.</p>
    </div>
  </div>
</template>

<style scoped>
.markets-screen {
  display: flex;
  flex-direction: column;
  height: 100%;
  padding: 16px;
}
.header-bar {
  display: flex;
  gap: 8px;
  margin-bottom: 16px;
}
.search-input {
  flex: 1;
  padding: 8px 12px;
  border: 1px solid var(--color-border);
  border-radius: 6px;
  background: var(--color-bg-secondary);
  color: var(--color-text-primary);
  font-size: 14px;
}
.search-input:focus {
  outline: none;
  border-color: var(--color-accent);
}
.btn-primary {
  padding: 8px 16px;
  border: none;
  border-radius: 6px;
  background: var(--color-accent);
  color: #fff;
  cursor: pointer;
  font-size: 14px;
}
.btn-primary:hover {
  opacity: 0.9;
}
.content {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
}
.greeting {
  font-size: 18px;
  color: var(--color-accent);
}
.hint {
  color: var(--color-text-secondary);
  font-size: 14px;
}
</style>
