import { defineStore } from 'pinia'
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'

export interface Quote {
  symbol: string
  price: number
  change: number
  changePercent: number
  volume: number
  high: number
  low: number
}

export const useMarketStore = defineStore('market', () => {
  const quotes = ref<Record<string, Quote>>({})
  const loading = ref(false)

  async function fetchQuote(symbol: string) {
    loading.value = true
    try {
      const data = await invoke<Quote>('get_quote', { symbol })
      quotes.value[symbol] = data
    } finally {
      loading.value = false
    }
  }

  return { quotes, loading, fetchQuote }
})
