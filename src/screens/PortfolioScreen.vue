<script setup lang="ts">
import { ref } from 'vue'

interface Holding {
  symbol: string
  name: string
  shares: number
  avg_cost: number
  current_price: number
  total_value: number
  pnl: number
  pnl_percent: number
}

const holdings = ref<Holding[]>([
  { symbol: 'AAPL', name: 'Apple Inc.', shares: 100, avg_cost: 180.50, current_price: 210.30, total_value: 21030, pnl: 2980, pnl_percent: 16.5 },
  { symbol: 'TSLA', name: 'Tesla Inc.', shares: 50, avg_cost: 250.00, current_price: 265.80, total_value: 13290, pnl: 790, pnl_percent: 6.3 },
  { symbol: 'NVDA', name: 'NVIDIA Corp.', shares: 75, avg_cost: 95.20, current_price: 125.40, total_value: 9405, pnl: 2265, pnl_percent: 31.7 },
  { symbol: 'MSFT', name: 'Microsoft Corp.', shares: 60, avg_cost: 380.00, current_price: 405.50, total_value: 24330, pnl: 1530, pnl_percent: 6.7 },
])

const totalValue = computed(() => holdings.value.reduce((s, h) => s + h.total_value, 0))
const totalPnl = computed(() => holdings.value.reduce((s, h) => s + h.pnl, 0))
const totalPnlPercent = computed(() => holdings.value.length ? (totalPnl.value / (totalValue.value - totalPnl.value) * 100) : 0)

import { computed } from 'vue'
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
          <td class="name">{{ h.name }}</td>
          <td>{{ h.shares }}</td>
          <td>${{ h.avg_cost.toFixed(2) }}</td>
          <td>${{ h.current_price.toFixed(2) }}</td>
          <td>${{ h.total_value.toLocaleString() }}</td>
          <td :class="h.pnl >= 0 ? 'up' : 'down'">${{ h.pnl >= 0 ? '+' : '' }}{{ h.pnl.toLocaleString() }}</td>
          <td :class="h.pnl_percent >= 0 ? 'up' : 'down'">{{ h.pnl_percent >= 0 ? '+' : '' }}{{ h.pnl_percent.toFixed(1) }}%</td>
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
