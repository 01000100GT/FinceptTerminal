<script setup lang="ts">
import { ref, onMounted, onUnmounted } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { useDataHub } from '@/composables/useDataHub'
import StockChart from '@/components/charts/StockChart.vue'

interface Quote {
  symbol: string
  price: number
  change: number
  change_percent: number
  volume: number
  high: number
  low: number
  open: number
}

interface Candle {
  timestamp: number
  open: number
  high: number
  low: number
  close: number
  volume: number
}

const searchQuery = ref('')
const searchResults = ref<Quote[]>([])
const selectedSymbol = ref('AAPL')
const candleData = ref<Candle[]>([])
const autoRefresh = ref(true)
const loading = ref(false)
const chartQuote = useDataHub<Quote>(`market:quote:${selectedSymbol.value}`)

let refreshTimer: ReturnType<typeof setInterval> | null = null

async function search() {
  if (!searchQuery.value.trim()) return
  loading.value = true
  try {
    const symbols = await invoke<string[]>('search_symbols', { query: searchQuery.value })
    if (symbols.length > 0) {
      selectedSymbol.value = symbols[0]
      await Promise.all([fetchQuotes(), fetchCandles()])
    }
  } finally {
    loading.value = false
  }
}

async function fetchQuotes() {
  try {
    await invoke('get_quotes', { symbols: [selectedSymbol.value] })
  } catch (e) {
    console.error('Failed to fetch quotes:', e)
  }
}

async function fetchCandles() {
  candleData.value = generateMockCandles(selectedSymbol.value)
}

function generateMockCandles(symbol: string): Candle[] {
  const now = Math.floor(Date.now() / 1000)
  const day = 86400
  let price = symbol === 'AAPL' ? 210 : symbol === 'TSLA' ? 260 : symbol === 'NVDA' ? 125 : 100
  const candles: Candle[] = []

  for (let i = 90; i >= 0; i--) {
    const change = (Math.random() - 0.48) * price * 0.04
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
  fetchQuotes()
  fetchCandles()
  refreshTimer = setInterval(() => {
    if (autoRefresh.value) {
      fetchQuotes()
    }
  }, 5000)
})

onUnmounted(() => {
  if (refreshTimer) clearInterval(refreshTimer)
})
</script>

<template>
  <div class="markets-screen">
    <div class="header-bar">
      <input
        v-model="searchQuery"
        placeholder="Search symbol (e.g. AAPL, TSLA, NVDA)..."
        class="search-input"
        @keyup.enter="search"
      />
      <button class="btn-primary" :disabled="loading" @click="search">
        {{ loading ? 'Searching...' : 'Search' }}
      </button>
      <label class="auto-label">
        <input v-model="autoRefresh" type="checkbox" />
        Auto-refresh
      </label>
    </div>

    <div class="main-content">
      <div class="chart-section">
        <div class="symbol-header">
          <h2>{{ selectedSymbol }}</h2>
          <span v-if="chartQuote" :class="(chartQuote as Quote).change >= 0 ? 'up' : 'down'">
            ${{ (chartQuote as Quote).price?.toFixed(2) }}
            <span class="change">({{ (chartQuote as Quote).change >= 0 ? '+' : '' }}{{ (chartQuote as Quote).change?.toFixed(2) }})</span>
          </span>
        </div>
        <StockChart :data="candleData" :symbol="selectedSymbol" />
      </div>

      <div class="quotes-section">
        <h3>Quotes</h3>
        <table class="quotes-table">
          <thead>
            <tr>
              <th>Symbol</th>
              <th>Price</th>
              <th>Change</th>
              <th>Change%</th>
              <th>Volume</th>
              <th>High</th>
              <th>Low</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="q in searchResults" :key="q.symbol">
              <td class="sym">{{ q.symbol }}</td>
              <td>${{ q.price.toFixed(2) }}</td>
              <td :class="q.change >= 0 ? 'up' : 'down'">{{ q.change >= 0 ? '+' : '' }}{{ q.change.toFixed(2) }}</td>
              <td :class="q.change_percent >= 0 ? 'up' : 'down'">{{ q.change_percent >= 0 ? '+' : '' }}{{ q.change_percent.toFixed(2) }}%</td>
              <td>{{ (q.volume / 1_000_000).toFixed(1) }}M</td>
              <td>${{ q.high.toFixed(2) }}</td>
              <td>${{ q.low.toFixed(2) }}</td>
            </tr>
            <tr v-if="searchResults.length === 0">
              <td colspan="7" class="empty-row">Search for symbols to see quotes</td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>
  </div>
</template>

<style scoped>
.markets-screen {
  display: flex;
  flex-direction: column;
  height: 100%;
  padding: 16px;
  gap: 16px;
}
.header-bar {
  display: flex;
  gap: 8px;
  align-items: center;
}
.search-input {
  flex: 1;
  max-width: 400px;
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
.btn-primary:disabled {
  opacity: 0.6;
  cursor: not-allowed;
}
.auto-label {
  color: var(--color-text-secondary);
  font-size: 13px;
  display: flex;
  align-items: center;
  gap: 4px;
  margin-left: auto;
}
.main-content {
  display: flex;
  gap: 16px;
  flex: 1;
  min-height: 0;
}
.chart-section {
  flex: 2;
  display: flex;
  flex-direction: column;
  background: var(--color-bg-secondary);
  border: 1px solid var(--color-border);
  border-radius: 8px;
  padding: 16px;
}
.symbol-header {
  display: flex;
  align-items: baseline;
  gap: 12px;
  margin-bottom: 8px;
}
.symbol-header h2 {
  font-size: 24px;
  font-weight: 600;
}
.up { color: var(--color-success); }
.down { color: var(--color-danger); }
.change { font-size: 14px; }
.quotes-section {
  flex: 1;
  background: var(--color-bg-secondary);
  border: 1px solid var(--color-border);
  border-radius: 8px;
  padding: 16px;
  overflow-y: auto;
}
.quotes-section h3 {
  margin-bottom: 12px;
  font-size: 16px;
}
.quotes-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 13px;
}
.quotes-table th {
  text-align: left;
  padding: 6px 8px;
  border-bottom: 1px solid var(--color-border);
  color: var(--color-text-secondary);
  font-weight: 500;
}
.quotes-table td {
  padding: 6px 8px;
  border-bottom: 1px solid var(--color-border);
}
.quotes-table .sym {
  font-weight: 600;
}
.empty-row {
  text-align: center;
  color: var(--color-text-secondary);
  padding: 24px !important;
}
</style>
