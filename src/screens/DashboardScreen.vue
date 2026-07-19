<script setup lang="ts">
import { ref, onMounted } from 'vue'
import DashboardLayout from '@/components/layout/DashboardLayout.vue'
import StockChart from '@/components/charts/StockChart.vue'

interface Candle {
  timestamp: number
  open: number
  high: number
  low: number
  close: number
  volume: number
}

const DEFAULT_LAYOUT = [40, 35, 25]
const STORAGE_KEY = 'fincept_dashboard_layout'

const layoutSizes = ref<number[]>([...getSavedLayout()])
const candleData = ref<Candle[]>([])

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

function generateMockCandles(): Candle[] {
  const now = Math.floor(Date.now() / 1000)
  const day = 86400
  let price = 210
  const candles: Candle[] = []
  for (let i = 60; i >= 0; i--) {
    const change = (Math.random() - 0.48) * price * 0.03
    const open = price
    const close = price + change
    const high = Math.max(open, close) + Math.random() * Math.abs(change) * 0.5
    const low = Math.min(open, close) - Math.random() * Math.abs(change) * 0.5
    candles.push({
      timestamp: now - i * day,
      open: Math.round(open * 100) / 100,
      high: Math.round(high * 100) / 100,
      low: Math.round(low * 100) / 100,
      close: Math.round(close * 100) / 100,
      volume: Math.round(Math.random() * 50_000_000 + 10_000_000),
    })
    price = close
  }
  return candles
}

onMounted(() => {
  candleData.value = generateMockCandles()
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
              <span class="value up">5,432.10 <small>+0.32%</small></span>
            </div>
            <div class="summary-item">
              <span class="label">NASDAQ</span>
              <span class="value up">17,123.45 <small>+0.51%</small></span>
            </div>
            <div class="summary-item">
              <span class="label">DOW</span>
              <span class="value down">38,765.23 <small>-0.12%</small></span>
            </div>
            <div class="summary-item">
              <span class="label">VIX</span>
              <span class="value down">14.32 <small>-2.1%</small></span>
            </div>
          </div>
        </div>
      </template>
      <template #pane-1>
        <div class="widget chart-widget">
          <h3 class="widget-title">AAPL 60D</h3>
          <StockChart :data="candleData" symbol="AAPL" />
        </div>
      </template>
      <template #pane-2>
        <div class="widget watchlist-widget">
          <h3 class="widget-title">Watchlist</h3>
          <div class="watchlist-items">
            <div v-for="item in ['AAPL', 'TSLA', 'NVDA', 'MSFT', 'GOOGL']" :key="item" class="watch-item">
              <span class="sym">{{ item }}</span>
              <span class="price">${{ (Math.random() * 500 + 50).toFixed(2) }}</span>
              <span :class="['chg', Math.random() > 0.5 ? 'up' : 'down']">
                {{ (Math.random() > 0.5 ? '+' : '') + (Math.random() * 5).toFixed(2) + '%' }}
              </span>
            </div>
          </div>
        </div>
      </template>
    </DashboardLayout>
  </div>
</template>

<style scoped>
.dashboard {
  height: 100%;
  padding: 0;
}
.widget {
  height: 100%;
  padding: 12px;
  overflow-y: auto;
}
.widget-title {
  font-size: 13px;
  font-weight: 600;
  color: var(--color-text-secondary);
  text-transform: uppercase;
  letter-spacing: 0.5px;
  margin-bottom: 12px;
  padding-bottom: 8px;
  border-bottom: 1px solid var(--color-border);
}
.summary-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 12px;
}
.summary-item {
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.summary-item .label {
  font-size: 12px;
  color: var(--color-text-secondary);
}
.summary-item .value {
  font-size: 16px;
  font-weight: 600;
}
.up { color: var(--color-success); }
.down { color: var(--color-danger); }
.watchlist-items {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.watch-item {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 8px;
  border-radius: 4px;
  background: var(--color-bg-tertiary);
}
.watch-item .sym {
  font-weight: 600;
  width: 60px;
}
.watch-item .price {
  flex: 1;
  text-align: right;
}
.watch-item .chg {
  width: 70px;
  text-align: right;
  font-size: 13px;
}
</style>
