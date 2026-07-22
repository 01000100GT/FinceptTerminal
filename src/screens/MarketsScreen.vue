<script setup lang="ts">
import { ref, onMounted, onUnmounted } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { useDataHub } from '@/composables/useDataHub'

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

interface SymbolInfo {
  symbol: string
  name: string
  market: string
}

const searchQuery = ref('')
const searchResults = ref<SymbolInfo[]>([])
const quotes = ref<Quote[]>([])
const selectedSymbol = ref('^GSPC')
const loading = ref(false)
const selectedTopic = ref('market:quote:^GSPC')
const selectedQuote = useDataHub<Quote>(selectedTopic)

let refreshTimer: ReturnType<typeof setInterval> | null = null
let requestVersion = 0

function setSelectedSymbol(symbol: string) {
  selectedSymbol.value = symbol
  selectedTopic.value = `market:quote:${symbol}`
}

async function search() {
  if (!searchQuery.value.trim()) {
    searchResults.value = []
    quotes.value = []
    return
  }
  const version = ++requestVersion
  loading.value = true
  try {
    const results = await invoke<SymbolInfo[]>('search_symbols_info', { query: searchQuery.value })
    if (version !== requestVersion) return
    searchResults.value = results

    if (results.length > 0) {
      setSelectedSymbol(results[0].symbol)
      const symbols = results.map(r => r.symbol)
      const q = await invoke<Quote[]>('get_quotes', { symbols })
      if (version !== requestVersion) return
      quotes.value = q
    } else {
      quotes.value = []
    }
  } catch {
    if (version === requestVersion) quotes.value = []
  } finally {
    if (version === requestVersion) loading.value = false
  }
}

function selectSymbol(sym: string) {
  setSelectedSymbol(sym)
  const q = quotes.value.find(q => q.symbol === sym)
  if (q) {
    selectedSymbol.value = q.symbol
  }
}

async function refreshQuotes() {
  if (searchResults.value.length === 0) return
  const version = requestVersion
  const symbols = searchResults.value.map(r => r.symbol)
  try {
    const q = await invoke<Quote[]>('get_quotes', { symbols })
    if (version === requestVersion) quotes.value = q
  } catch {
    if (version === requestVersion) quotes.value = []
  }
}

function marketBadge(market: string): string {
  const map: Record<string, string> = {
    'US': 'US', 'CN-SH': 'SH', 'CN-SZ': 'SZ', 'HK': 'HK',
    'JP': 'JP', 'UK': 'UK', 'DE': 'DE', 'FR': 'FR',
    'IN': 'IN', 'CRYPTO': '₿', 'FX': 'FX', 'COM': '⚡',
  }
  return map[market] || market
}

onMounted(async () => {
  const version = requestVersion
  const symbols = ['^GSPC', '^IXIC', '^DJI', '^VIX']
  try {
    const q = await invoke<Quote[]>('get_quotes', { symbols })
    if (version === requestVersion) {
      quotes.value = q
      searchResults.value = symbols.map(s => ({ symbol: s, name: '', market: 'US' }))
    }
  } catch {
    if (version === requestVersion) quotes.value = []
  }

  refreshTimer = setInterval(refreshQuotes, 30000)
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
        placeholder="Search: AAPL, 600036, 0700.HK, ^GSPC..."
        class="search-input"
        @keyup.enter="search"
      />
      <button class="btn-primary" :disabled="loading" @click="search">
        {{ loading ? 'Searching...' : 'Search' }}
      </button>
    </div>

    <div class="main-content">
      <div class="quotes-section">
        <div class="section-title">
          <h3>Quotes</h3>
          <span class="count">{{ quotes.length }} symbols</span>
        </div>
        <table class="quotes-table">
          <thead>
            <tr>
              <th>Symbol</th>
              <th>Market</th>
              <th>Price</th>
              <th>Chg</th>
              <th>Chg%</th>
              <th>Vol</th>
              <th>High</th>
              <th>Low</th>
            </tr>
          </thead>
          <tbody>
            <tr
              v-for="q in quotes"
              :key="q.symbol"
              :class="['quote-row', { active: q.symbol === selectedSymbol }]"
              @click="selectSymbol(q.symbol)"
            >
              <td class="sym">{{ q.symbol }}</td>
              <td>
                <span class="badge">{{ marketBadge(searchResults.find(s => s.symbol === q.symbol)?.market || '') }}</span>
              </td>
              <td class="price">${{ q.price?.toFixed(2) }}</td>
              <td :class="q.change >= 0 ? 'up' : 'down'">{{ q.change >= 0 ? '+' : '' }}{{ q.change?.toFixed(2) }}</td>
              <td :class="q.change_percent >= 0 ? 'up' : 'down'">{{ q.change_percent >= 0 ? '+' : '' }}{{ q.change_percent?.toFixed(2) }}%</td>
              <td class="vol">{{ (q.volume / 1_000_000).toFixed(1) }}M</td>
              <td>${{ q.high?.toFixed(2) }}</td>
              <td>${{ q.low?.toFixed(2) }}</td>
            </tr>
            <tr v-if="quotes.length === 0 && !loading">
              <td colspan="8" class="empty-row">
                Search for symbols (e.g. AAPL, 600036.SS, 0700.HK, BTC-USD)
              </td>
            </tr>
          </tbody>
        </table>
      </div>

      <div class="detail-section">
        <div v-if="selectedQuote" class="detail-card">
          <h2>{{ selectedSymbol }}</h2>
          <div class="big-price" :class="(selectedQuote as Quote).change >= 0 ? 'up' : 'down'">
            ${{ (selectedQuote as Quote).price?.toFixed(2) }}
            <span class="big-change">
              {{ (selectedQuote as Quote).change >= 0 ? '+' : '' }}{{ (selectedQuote as Quote).change?.toFixed(2) }}
              ({{ (selectedQuote as Quote).change_percent >= 0 ? '+' : '' }}{{ (selectedQuote as Quote).change_percent?.toFixed(2) }}%)
            </span>
          </div>
          <div class="detail-grid">
            <div class="detail-item"><span>Open</span><span>${{ (selectedQuote as Quote).open?.toFixed(2) }}</span></div>
            <div class="detail-item"><span>High</span><span>${{ (selectedQuote as Quote).high?.toFixed(2) }}</span></div>
            <div class="detail-item"><span>Low</span><span>${{ (selectedQuote as Quote).low?.toFixed(2) }}</span></div>
            <div class="detail-item"><span>Volume</span><span>{{ ((selectedQuote as Quote).volume / 1_000_000).toFixed(1) }}M</span></div>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.markets-screen { display: flex; flex-direction: column; height: 100%; padding: 16px; gap: 16px; }
.header-bar { display: flex; gap: 8px; align-items: center; }
.search-input { flex: 1; max-width: 500px; padding: 8px 12px; border: 1px solid var(--color-border); border-radius: 6px; background: var(--color-bg-secondary); color: var(--color-text-primary); font-size: 14px; }
.search-input:focus { outline: none; border-color: var(--color-accent); }
.btn-primary { padding: 8px 16px; border: none; border-radius: 6px; background: var(--color-accent); color: #fff; cursor: pointer; font-size: 14px; }
.btn-primary:disabled { opacity: 0.6; }
.main-content { display: flex; gap: 16px; flex: 1; min-height: 0; }
.section-title { display: flex; align-items: baseline; gap: 8px; margin-bottom: 12px; }
.section-title h3 { font-size: 16px; }
.count { font-size: 12px; color: var(--color-text-secondary); }
.quotes-section { flex: 3; display: flex; flex-direction: column; overflow: hidden; }
.quotes-table { width: 100%; border-collapse: collapse; font-size: 13px; }
.quotes-table th { text-align: left; padding: 8px; border-bottom: 2px solid var(--color-border); color: var(--color-text-secondary); font-weight: 500; position: sticky; top: 0; background: var(--color-bg-primary); }
.quotes-table td { padding: 8px; border-bottom: 1px solid var(--color-border); }
.quote-row { cursor: pointer; }
.quote-row:hover { background: var(--color-bg-tertiary); }
.quote-row.active { background: var(--color-bg-tertiary); border-left: 2px solid var(--color-accent); }
.sym { font-weight: 600; font-family: var(--font-mono); }
.up { color: var(--color-success); }
.down { color: var(--color-danger); }
.price { font-family: var(--font-mono); }
.vol { color: var(--color-text-secondary); font-family: var(--font-mono); }
.badge { background: var(--color-bg-tertiary); padding: 2px 6px; border-radius: 3px; font-size: 11px; }
.empty-row { text-align: center; color: var(--color-text-secondary); padding: 40px !important; }
.detail-section { flex: 1; min-width: 250px; }
.detail-card { background: var(--color-bg-secondary); border: 1px solid var(--color-border); border-radius: 8px; padding: 20px; }
.detail-card h2 { font-size: 20px; margin-bottom: 8px; }
.big-price { font-size: 28px; font-weight: 700; }
.big-change { font-size: 16px; font-weight: 500; margin-left: 8px; }
.detail-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; margin-top: 16px; }
.detail-item { display: flex; flex-direction: column; gap: 2px; }
.detail-item span:first-child { font-size: 11px; color: var(--color-text-secondary); text-transform: uppercase; }
.detail-item span:last-child { font-size: 15px; font-weight: 500; font-family: var(--font-mono); }
</style>
