<script setup lang="ts">
import { ref, onMounted } from 'vue'

interface NewsItem {
  id: string
  title: string
  source: string
  url: string
  published_at: string
  summary: string
  symbols: string[]
}

const news = ref<NewsItem[]>([])
const selected = ref<NewsItem | null>(null)
const loading = ref(true)

function generateMockNews(): NewsItem[] {
  const headlines = [
    { title: 'Fed Holds Rates Steady, Signals Potential Cut in September', source: 'Reuters', symbols: ['SPY', 'QQQ'] },
    { title: 'Apple Reports Record Q3 Earnings, Services Revenue Up 14%', source: 'Bloomberg', symbols: ['AAPL'] },
    { title: 'Tesla Deliveries Beat Estimates, Stock Surges 6%', source: 'CNBC', symbols: ['TSLA'] },
    { title: 'NVIDIA Announces New AI Chip Platform, Partners with Microsoft', source: 'WSJ', symbols: ['NVDA', 'MSFT'] },
    { title: 'Oil Prices Slide as OPEC+ Signals Increased Production', source: 'Financial Times', symbols: ['XOM', 'CVX'] },
    { title: 'Bitcoin Breaks $100K for First Time, Crypto Market Cap Hits $4T', source: 'CoinDesk', symbols: ['BTC'] },
    { title: 'EU Announces Digital Euro Framework, Banks React', source: 'Reuters', symbols: [] },
    { title: 'Amazon Launches AI-Powered Shopping Assistant', source: 'TechCrunch', symbols: ['AMZN'] },
    { title: 'Gold Hits All-Time High Amid Geopolitical Tensions', source: 'Bloomberg', symbols: ['GLD'] },
    { title: 'Meta Reports Strong Ad Revenue, VR Division Still Losing Money', source: 'CNBC', symbols: ['META'] },
  ]
  return headlines.map((h, i) => ({
    id: `news-${i}`,
    ...h,
    url: '#',
    published_at: new Date(Date.now() - Math.random() * 86400000 * 7).toISOString(),
    summary: `${h.title}. Analysts remain cautiously optimistic about the sector outlook. Market participants are closely watching upcoming economic data for further direction.`,
  }))
}

function select(item: NewsItem) {
  selected.value = item
}

function timeAgo(iso: string): string {
  const diff = Date.now() - new Date(iso).getTime()
  const hours = Math.floor(diff / 3600000)
  if (hours < 1) return 'Just now'
  if (hours < 24) return `${hours}h ago`
  return `${Math.floor(hours / 24)}d ago`
}

onMounted(() => {
  news.value = generateMockNews()
  loading.value = false
})
</script>

<template>
  <div class="news-screen">
    <div class="news-list-panel">
      <h2>News</h2>
      <div v-if="loading" class="loading">Loading...</div>
      <div v-else class="news-list">
        <div
          v-for="item in news"
          :key="item.id"
          :class="['news-card', { active: selected?.id === item.id }]"
          @click="select(item)"
        >
          <div class="news-meta">
            <span class="source">{{ item.source }}</span>
            <span class="time">{{ timeAgo(item.published_at) }}</span>
          </div>
          <h3>{{ item.title }}</h3>
          <div v-if="item.symbols.length" class="tags">
            <span v-for="sym in item.symbols" :key="sym" class="tag">{{ sym }}</span>
          </div>
        </div>
      </div>
    </div>
    <div class="news-detail-panel">
      <div v-if="selected" class="detail">
        <div class="detail-meta">
          <span class="source">{{ selected.source }}</span>
          <span class="time">{{ new Date(selected.published_at).toLocaleDateString() }}</span>
        </div>
        <h2>{{ selected.title }}</h2>
        <p class="summary">{{ selected.summary }}</p>
        <div v-if="selected.symbols.length" class="tags">
          <span v-for="sym in selected.symbols" :key="sym" class="tag">{{ sym }}</span>
        </div>
      </div>
      <div v-else class="no-selection">
        <p>Select a news article to read</p>
      </div>
    </div>
  </div>
</template>

<style scoped>
.news-screen {
  display: flex;
  height: 100%;
}
.news-list-panel {
  width: 380px;
  min-width: 300px;
  border-right: 1px solid var(--color-border);
  padding: 16px;
  overflow-y: auto;
}
.news-list-panel h2 {
  font-size: 18px;
  margin-bottom: 16px;
}
.news-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.news-card {
  padding: 12px;
  border-radius: 6px;
  cursor: pointer;
  border: 1px solid transparent;
}
.news-card:hover {
  background: var(--color-bg-tertiary);
}
.news-card.active {
  border-color: var(--color-accent);
  background: var(--color-bg-tertiary);
}
.news-meta {
  display: flex;
  justify-content: space-between;
  margin-bottom: 4px;
}
.source { font-size: 12px; color: var(--color-accent); font-weight: 500; }
.time { font-size: 12px; color: var(--color-text-secondary); }
.news-card h3 {
  font-size: 14px;
  font-weight: 500;
  line-height: 1.4;
}
.tags {
  display: flex;
  gap: 4px;
  margin-top: 6px;
}
.tag {
  background: var(--color-bg-tertiary);
  color: var(--color-accent);
  padding: 2px 6px;
  border-radius: 3px;
  font-size: 11px;
}
.news-detail-panel {
  flex: 1;
  padding: 24px;
  overflow-y: auto;
}
.detail-meta {
  display: flex;
  gap: 12px;
  margin-bottom: 12px;
}
.detail h2 {
  font-size: 22px;
  margin-bottom: 16px;
  line-height: 1.3;
}
.summary {
  color: var(--color-text-secondary);
  line-height: 1.6;
  font-size: 15px;
}
.no-selection {
  display: flex;
  align-items: center;
  justify-content: center;
  height: 100%;
  color: var(--color-text-secondary);
}
.loading {
  text-align: center;
  padding: 40px;
  color: var(--color-text-secondary);
}
</style>
