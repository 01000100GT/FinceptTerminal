<script setup lang="ts">
import { ref, watch } from 'vue'
import { useDataHub } from '@/composables/useDataHub'

interface NewsArticle {
  id: string
  headline: string
  summary: string
  source: string
  link: string
  category: string
  region: string
  sort_ts: number
  tier: number
}

const newsData = useDataHub<NewsArticle[]>('news:general')
const news = ref<NewsArticle[]>([])
const selected = ref<NewsArticle | null>(null)

watch(newsData, (val) => {
  if (val && Array.isArray(val)) {
    news.value = val
    if (!selected.value && val.length > 0) {
      selected.value = val[0]
    }
  }
}, { immediate: true })

function select(item: NewsArticle) {
  selected.value = item
}

function timeAgo(ts: number): string {
  const diff = Date.now() - ts * 1000
  const hours = Math.floor(diff / 3600000)
  if (hours < 1) return 'Just now'
  if (hours < 24) return `${hours}h ago`
  return `${Math.floor(hours / 24)}d ago`
}
</script>

<template>
  <div class="news-screen">
    <div class="news-list-panel">
      <h2>News <span class="count">({{ news.length }})</span></h2>
      <div class="news-list">
        <div
          v-for="item in news"
          :key="item.id"
          :class="['news-card', { active: selected?.id === item.id }]"
          @click="select(item)"
        >
          <div class="news-meta">
            <span class="source">{{ item.source }}</span>
            <span class="time">{{ timeAgo(item.sort_ts) }}</span>
          </div>
          <h3>{{ item.headline }}</h3>
        </div>
        <div v-if="news.length === 0" class="loading">
          Waiting for news data...
        </div>
      </div>
    </div>
    <div class="news-detail-panel">
      <div v-if="selected" class="detail">
        <div class="detail-meta">
          <span class="source">{{ selected.source }}</span>
          <span class="time">{{ new Date(selected.sort_ts * 1000).toLocaleDateString() }}</span>
        </div>
        <h2>{{ selected.headline }}</h2>
        <p class="summary">{{ selected.summary }}</p>
        <p class="category">{{ selected.category }} / {{ selected.region }}</p>
      </div>
      <div v-else class="no-selection">
        <p>Select a news article to read</p>
      </div>
    </div>
  </div>
</template>

<style scoped>
.news-screen { display: flex; height: 100%; }
.news-list-panel { width: 380px; min-width: 300px; border-right: 1px solid var(--color-border); padding: 16px; overflow-y: auto; }
.news-list-panel h2 { font-size: 18px; margin-bottom: 16px; }
.count { color: var(--color-text-secondary); font-size: 13px; }
.news-list { display: flex; flex-direction: column; gap: 8px; }
.news-card { padding: 12px; border-radius: 6px; cursor: pointer; border: 1px solid transparent; }
.news-card:hover { background: var(--color-bg-tertiary); }
.news-card.active { border-color: var(--color-accent); background: var(--color-bg-tertiary); }
.news-meta { display: flex; justify-content: space-between; margin-bottom: 4px; }
.source { font-size: 12px; color: var(--color-accent); font-weight: 500; }
.time { font-size: 12px; color: var(--color-text-secondary); }
.news-card h3 { font-size: 14px; font-weight: 500; line-height: 1.4; }
.news-detail-panel { flex: 1; padding: 24px; overflow-y: auto; }
.detail-meta { display: flex; gap: 12px; margin-bottom: 12px; }
.detail h2 { font-size: 22px; margin-bottom: 16px; line-height: 1.3; }
.summary { color: var(--color-text-secondary); line-height: 1.6; font-size: 15px; }
.category { margin-top: 12px; font-size: 12px; color: var(--color-text-secondary); }
.no-selection { display: flex; align-items: center; justify-content: center; height: 100%; color: var(--color-text-secondary); }
.loading { text-align: center; padding: 40px; color: var(--color-text-secondary); }
</style>
