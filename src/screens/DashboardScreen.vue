<script setup lang="ts">
import { ref, onMounted } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { useDataHub } from '@/composables/useDataHub'
import DashboardLayout from '@/components/layout/DashboardLayout.vue'
import StockChart from '@/components/charts/StockChart.vue'

interface Quote {
  price: number
  change: number
  change_percent: number
}

const DEFAULT_LAYOUT = [40, 35, 25]
const STORAGE_KEY = 'fincept_dashboard_layout'

const layoutSizes = ref<number[]>([...getSavedLayout()])
const spx = useDataHub<Quote>('market:quote:^GSPC')
const ndx = useDataHub<Quote>('market:quote:^IXIC')
const dow = useDataHub<Quote>('market:quote:^DJI')
const vix = useDataHub<Quote>('market:quote:^VIX')

function getSavedLayout(): number[] {
  try {
    const saved = localStorage.getItem(STORAGE_KEY)
    return saved ? JSON.parse(saved) : DEFAULT_LAYOUT
  } catch {
    return DEFAULT_LAYOUT
  }
}

function onLayoutChange(sizes: number[]) {
  layoutSizes.value = sizes
  localStorage.setItem(STORAGE_KEY, JSON.stringify(sizes))
}

onMounted(async () => {
  // Trigger market data refresh on load
  try {
    await invoke('get_quotes', { symbols: ['^GSPC', '^IXIC', '^DJI', '^VIX'] })
  } catch {}
})
</script>

<template>
  <div class="dashboard">
    <DashboardLayout :layout="layoutSizes" @update:layout="onLayoutChange">
      <template #pane-0>
        <div class="widget market-summary">
          <h3 class="widget-title">Market Summary</h3>
          <div class="summary-grid">
            <div class="summary-item">
              <span class="label">S&P 500</span>
              <span v-if="spx" :class="['value', (spx as Quote).change >= 0 ? 'up' : 'down']">
                ${{ (spx as Quote).price?.toFixed(2) }} <small>{{ (spx as Quote).change >= 0 ? '+' : '' }}{{ (spx as Quote).change_percent?.toFixed(2) }}%</small>
              </span>
              <span v-else class="value dim">Loading...</span>
            </div>
            <div class="summary-item">
              <span class="label">NASDAQ</span>
              <span v-if="ndx" :class="['value', (ndx as Quote).change >= 0 ? 'up' : 'down']">
                ${{ (ndx as Quote).price?.toFixed(2) }} <small>{{ (ndx as Quote).change >= 0 ? '+' : '' }}{{ (ndx as Quote).change_percent?.toFixed(2) }}%</small>
              </span>
              <span v-else class="value dim">Loading...</span>
            </div>
            <div class="summary-item">
              <span class="label">DOW</span>
              <span v-if="dow" :class="['value', (dow as Quote).change >= 0 ? 'up' : 'down']">
                ${{ (dow as Quote).price?.toFixed(2) }} <small>{{ (dow as Quote).change >= 0 ? '+' : '' }}{{ (dow as Quote).change_percent?.toFixed(2) }}%</small>
              </span>
              <span v-else class="value dim">Loading...</span>
            </div>
            <div class="summary-item">
              <span class="label">VIX</span>
              <span v-if="vix" :class="['value', (vix as Quote).change >= 0 ? 'up' : 'down']">
                ${{ (vix as Quote).price?.toFixed(2) }} <small>{{ (vix as Quote).change >= 0 ? '+' : '' }}{{ (vix as Quote).change_percent?.toFixed(2) }}%</small>
              </span>
              <span v-else class="value dim">Loading...</span>
            </div>
          </div>
        </div>
      </template>
      <template #pane-1>
        <div class="widget chart-widget">
          <h3 class="widget-title">S&P 500</h3>
          <StockChart :data="[]" symbol="^GSPC" />
        </div>
      </template>
      <template #pane-2>
        <div class="widget watchlist-widget">
          <h3 class="widget-title">Top Indices</h3>
          <div class="watchlist-items">
            <div class="watch-item"><span class="sym">^GSPC</span><span class="price">S&P 500</span></div>
            <div class="watch-item"><span class="sym">^IXIC</span><span class="price">NASDAQ</span></div>
            <div class="watch-item"><span class="sym">^DJI</span><span class="price">DOW</span></div>
            <div class="watch-item"><span class="sym">^VIX</span><span class="price">VIX</span></div>
            <div class="watch-item"><span class="sym">^RUT</span><span class="price">Russell 2000</span></div>
          </div>
        </div>
      </template>
    </DashboardLayout>
  </div>
</template>

<style scoped>
.dashboard { height: 100%; padding: 0; }
.widget { height: 100%; padding: 12px; overflow-y: auto; }
.widget-title { font-size: 13px; font-weight: 600; color: var(--color-text-secondary); text-transform: uppercase; letter-spacing: 0.5px; margin-bottom: 12px; padding-bottom: 8px; border-bottom: 1px solid var(--color-border); }
.summary-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
.summary-item { display: flex; flex-direction: column; gap: 4px; }
.summary-item .label { font-size: 12px; color: var(--color-text-secondary); }
.summary-item .value { font-size: 16px; font-weight: 600; }
.up { color: var(--color-success); }
.down { color: var(--color-danger); }
.dim { color: var(--color-text-secondary); }
.watchlist-items { display: flex; flex-direction: column; gap: 8px; }
.watch-item { display: flex; align-items: center; gap: 12px; padding: 8px; border-radius: 4px; background: var(--color-bg-tertiary); }
.watch-item .sym { font-weight: 600; width: 70px; }
.watch-item .price { flex: 1; text-align: right; color: var(--color-text-secondary); font-size: 13px; }
</style>
