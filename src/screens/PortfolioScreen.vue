<script setup lang="ts">
import { ref, computed, onMounted } from 'vue'
import { invoke } from '@tauri-apps/api/core'

interface Holding {
  symbol: string
  quantity: number
  avg_buy_price: number
  current_price: number
  market_value: number
  cost_basis: number
  unrealized_pnl: number
  unrealized_pnl_percent: number
  weight: number
}

const holdings = ref<Holding[]>([])

const totalValue = computed(() => holdings.value.reduce((s, h) => s + h.market_value, 0))
const totalPnl = computed(() => holdings.value.reduce((s, h) => s + h.unrealized_pnl, 0))
const totalPnlPercent = computed(() => holdings.value.length ? (totalPnl.value / (totalValue.value - totalPnl.value) * 100) : 0)

onMounted(async () => {
  try {
    const portfolios = await invoke<Array<{ holdings: Holding[]; total_market_value: number; total_cost_basis: number; total_unrealized_pnl: number; total_unrealized_pnl_percent: number }>>('get_portfolios')
    if (portfolios.length > 0) {
      holdings.value = portfolios[0].holdings
    }
  } catch {
    holdings.value = []
  }
})
</script>

<template>
  <div class="portfolio-screen">
    <div class="summary-cards">
      <div class="card">
        <span class="card-label">Total Value</span>
        <span class="card-value">${{ totalValue.toLocaleString() }}</span>
      </div>
      <div class="card">
        <span class="card-label">Total P&L</span>
        <span :class="['card-value', totalPnl >= 0 ? 'up' : 'down']">
          {{ totalPnl >= 0 ? '+' : '' }}${{ totalPnl.toLocaleString() }}
          ({{ totalPnlPercent >= 0 ? '+' : '' }}{{ totalPnlPercent.toFixed(1) }}%)
        </span>
      </div>
      <div class="card">
        <span class="card-label">Positions</span>
        <span class="card-value">{{ holdings.length }}</span>
      </div>
    </div>

    <table class="holdings-table">
      <thead>
        <tr>
          <th>Symbol</th>
          <th>Name</th>
          <th>Shares</th>
          <th>Avg Cost</th>
          <th>Current</th>
          <th>Value</th>
          <th>P&L</th>
          <th>P&L %</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="h in holdings" :key="h.symbol">
          <td class="sym">{{ h.symbol }}</td>
          <td class="name">{{ h.symbol }}</td>
          <td>{{ h.quantity }}</td>
          <td>${{ h.avg_buy_price.toFixed(2) }}</td>
          <td>${{ h.current_price.toFixed(2) }}</td>
          <td>${{ h.market_value.toLocaleString() }}</td>
          <td :class="h.unrealized_pnl >= 0 ? 'up' : 'down'">${{ h.unrealized_pnl >= 0 ? '+' : '' }}{{ h.unrealized_pnl.toLocaleString() }}</td>
          <td :class="h.unrealized_pnl_percent >= 0 ? 'up' : 'down'">{{ h.unrealized_pnl_percent >= 0 ? '+' : '' }}{{ h.unrealized_pnl_percent.toFixed(1) }}%</td>
        </tr>
      </tbody>
    </table>
  </div>
</template>

<style scoped>
.portfolio-screen {
  padding: 20px;
  height: 100%;
  overflow-y: auto;
}
.summary-cards {
  display: flex;
  gap: 16px;
  margin-bottom: 24px;
}
.card {
  flex: 1;
  background: var(--color-bg-secondary);
  border: 1px solid var(--color-border);
  border-radius: 8px;
  padding: 16px;
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.card-label {
  font-size: 12px;
  color: var(--color-text-secondary);
  text-transform: uppercase;
  letter-spacing: 0.5px;
}
.card-value {
  font-size: 22px;
  font-weight: 700;
}
.up { color: var(--color-success); }
.down { color: var(--color-danger); }
.holdings-table {
  width: 100%;
  border-collapse: collapse;
}
.holdings-table th {
  text-align: left;
  padding: 10px 12px;
  border-bottom: 2px solid var(--color-border);
  color: var(--color-text-secondary);
  font-size: 12px;
  text-transform: uppercase;
  letter-spacing: 0.5px;
}
.holdings-table td {
  padding: 10px 12px;
  border-bottom: 1px solid var(--color-border);
  font-size: 14px;
}
.holdings-table .sym {
  font-weight: 600;
}
.holdings-table .name {
  color: var(--color-text-secondary);
}
</style>
