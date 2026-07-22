<script setup lang="ts">
import { ref, computed, watch } from 'vue'
import { useDataHub } from '@/composables/useDataHub'
import { invoke } from '@tauri-apps/api/core'

// ── 18-field model (matching Rust NewsArticle) ──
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
  priority: string | null
  sentiment: string | null
  impact: string | null
  threat_level: string | null
  threat_cat: string | null
  threat_conf: number
  tickers: string | null
  lang: string | null
  source_flag: number
}

interface AnalysisResult {
  summary: string
  sentiment: { score: number; label: string; confidence: number }
  market_impact: { urgency: string; prediction: string }
  keywords: string[]
  key_points: string[]
  risk_signals: Record<string, { level: string; details: string } | null>
}

// ── DataHub subscription ──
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

// ── Filters ──
const CATEGORIES = ['ALL', 'MARKETS', 'EARNINGS', 'ECONOMIC', 'CRYPTO', 'GEOPOLITICS', 'ENERGY', 'TECH'] as const
const TIME_WINDOWS = ['1H', '6H', '24H', '7D'] as const

const filterCategory = ref<string>('ALL')
const filterTime = ref<string>('24H')
const searchQuery = ref('')

let debounceTimer: ReturnType<typeof setTimeout> | undefined
const searchDebounced = ref('')
watch(searchQuery, (val) => {
  clearTimeout(debounceTimer)
  debounceTimer = setTimeout(() => { searchDebounced.value = val }, 200)
})

const cutoffFor = (window: string): number => {
  const now = Math.floor(Date.now() / 1000)
  const map: Record<string, number> = { '1H': 3600, '6H': 21600, '24H': 86400, '7D': 604800 }
  return now - (map[window] ?? 86400)
}

const filteredNews = computed(() => {
  let list = news.value
  const cutoff = cutoffFor(filterTime.value)
  list = list.filter(a => a.sort_ts >= cutoff)
  if (filterCategory.value !== 'ALL') {
    list = list.filter(a => a.category === filterCategory.value)
  }
  const q = searchDebounced.value.toLowerCase().trim()
  if (q) {
    list = list.filter(a =>
      `${a.headline} ${a.summary} ${a.source} ${a.tickers ?? ''}`.toLowerCase().includes(q)
    )
  }
  return list
})

// ── Selection ──
function select(item: NewsArticle) {
  selected.value = item
  analysisResult.value = null
  analyzing.value = false
  analyzeError.value = ''
}

function timeAgo(ts: number): string {
  const diff = Date.now() - ts * 1000
  const hours = Math.floor(diff / 3600000)
  if (hours < 1) return 'Just now'
  if (hours < 24) return `${hours}h ago`
  return `${Math.floor(hours / 24)}d ago`
}

// ── Sentiment color ──
function sentimentColor(sentiment: string | null): string {
  if (sentiment === 'BULLISH') return 'var(--color-positive, #22c55e)'
  if (sentiment === 'BEARISH') return 'var(--color-negative, #ef4444)'
  return 'var(--color-text-secondary, #9ca3af)'
}

// ── Priority badge ──
function priorityBadge(p: string | null): string | null {
  if (!p) return null
  const map: Record<string, string> = { FLASH: '🔴', URGENT: '🟠', BREAKING: '🔴' }
  return `${map[p] ?? '⚪'} ${p}`
}

// ── Analyze ──
const analyzing = ref(false)
const analysisResult = ref<AnalysisResult | null>(null)
const analyzeError = ref('')

async function analyze() {
  if (!selected.value || analyzing.value) return
  analyzing.value = true
  analyzeError.value = ''
  analysisResult.value = null
  try {
    const result = await invoke<AnalysisResult>('analyze_news_article', {
      headline: selected.value.headline,
      summary: selected.value.summary,
      link: selected.value.link,
    })
    analysisResult.value = result
  } catch (e: any) {
    analyzeError.value = typeof e === 'string' ? e : (e?.message ?? String(e))
  } finally {
    analyzing.value = false
  }
}
</script>

<template>
  <div class="news-screen">
    <!-- ── Left: filter bar + list ── -->
    <div class="news-list-panel">
      <div class="filter-bar">
        <div class="filter-row categories">
          <button
            v-for="cat in CATEGORIES" :key="cat"
            :class="['cat-btn', { active: filterCategory === cat }]"
            @click="filterCategory = cat"
          >{{ cat }}</button>
        </div>
        <div class="filter-row secondary">
          <select v-model="filterTime" class="time-select">
            <option v-for="w in TIME_WINDOWS" :key="w" :value="w">{{ w }}</option>
          </select>
          <input
            v-model="searchQuery"
            type="text"
            class="search-box"
            placeholder="Search news..."
          />
        </div>
      </div>

      <div class="news-list">
        <div
          v-for="item in filteredNews"
          :key="item.id"
          :class="['news-card', { active: selected?.id === item.id }]"
          @click="select(item)"
        >
          <div class="sentiment-strip" :style="{ background: sentimentColor(item.sentiment) }" />
          <div class="card-body">
            <div class="news-meta">
              <span class="source">{{ item.source }}</span>
              <span class="time">{{ timeAgo(item.sort_ts) }}</span>
            </div>
            <h3>{{ item.headline }}</h3>
            <div class="card-tags">
              <span v-if="item.priority" class="tag priority-tag">{{ priorityBadge(item.priority) }}</span>
              <span class="tag sent-tag" :style="{ color: sentimentColor(item.sentiment) }">{{ item.sentiment ?? 'NEUTRAL' }}</span>
            </div>
          </div>
        </div>
        <div v-if="filteredNews.length === 0" class="loading">No matching news</div>
      </div>
    </div>

    <!-- ── Right: detail panel ── -->
    <div class="news-detail-panel">
      <div v-if="selected" class="detail">
        <div class="detail-meta">
          <span class="source">{{ selected.source }}</span>
          <span class="time">{{ new Date(selected.sort_ts * 1000).toLocaleDateString() }}</span>
          <span class="tier">Tier {{ selected.tier }}</span>
        </div>
        <h2>
          <span v-if="selected.priority" class="priority-badge">{{ selected.priority }}</span>
          {{ selected.headline }}
        </h2>
        <p class="summary">{{ selected.summary }}</p>

        <div class="detail-tags">
          <span class="tag">{{ selected.category }}</span>
          <span class="tag">{{ selected.region }}</span>
          <span v-if="selected.impact" class="tag">Impact: {{ selected.impact }}</span>
          <span v-if="selected.lang" class="tag">{{ selected.lang.toUpperCase() }}</span>
        </div>

        <div v-if="selected.tickers" class="tickers">
          <span v-for="tk in (selected.tickers ?? '').split(',').filter(Boolean)" :key="tk" class="ticker-chip">{{ tk.trim() }}</span>
        </div>

        <!-- Threat info -->
        <div v-if="selected.threat_level" class="threat-box">
          Threat: {{ selected.threat_level }}
          <span v-if="selected.threat_cat">({{ selected.threat_cat }}, conf: {{ (selected.threat_conf * 100).toFixed(0) }}%)</span>
        </div>

        <!-- Analyze -->
        <div class="analyze-section">
          <button class="analyze-btn" :disabled="analyzing" @click="analyze">
            {{ analyzing ? 'Analyzing...' : 'Analyze' }}
          </button>
          <p v-if="analyzeError" class="analyze-error">{{ analyzeError }}</p>
          <div v-if="analysisResult" class="analysis-result">
            <p class="analysis-summary">{{ analysisResult.summary }}</p>
            <ul v-if="analysisResult.key_points.length" class="key-points">
              <li v-for="(kp, i) in analysisResult.key_points" :key="i">{{ kp }}</li>
            </ul>
          </div>
        </div>
      </div>
      <div v-else class="no-selection">
        <p>Select a news article to read</p>
      </div>
    </div>
  </div>
</template>

<style scoped>
.news-screen { display: flex; height: 100%; }

/* ── Left panel ── */
.news-list-panel { width: 420px; min-width: 340px; border-right: 1px solid var(--color-border); display: flex; flex-direction: column; overflow: hidden; }
.filter-bar { padding: 12px 12px 8px; border-bottom: 1px solid var(--color-border); }
.filter-row { display: flex; gap: 4px; }
.filter-row.secondary { margin-top: 8px; gap: 8px; }
.cat-btn {
  flex: 1; padding: 4px 6px; font-size: 11px; border: 1px solid var(--color-border);
  border-radius: 4px; background: transparent; color: var(--color-text-secondary); cursor: pointer;
  white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
}
.cat-btn.active { background: var(--color-accent); color: white; border-color: var(--color-accent); }
.time-select { padding: 4px 8px; border: 1px solid var(--color-border); border-radius: 4px; background: var(--color-bg); color: var(--color-text); font-size: 13px; }
.search-box { flex: 1; padding: 4px 8px; border: 1px solid var(--color-border); border-radius: 4px; background: var(--color-bg); color: var(--color-text); font-size: 13px; }

/* ── News list ── */
.news-list { flex: 1; overflow-y: auto; padding: 8px 12px; display: flex; flex-direction: column; gap: 6px; }
.news-card { display: flex; border-radius: 6px; cursor: pointer; border: 1px solid transparent; overflow: hidden; }
.news-card:hover { background: var(--color-bg-tertiary); }
.news-card.active { border-color: var(--color-accent); background: var(--color-bg-tertiary); }
.sentiment-strip { width: 3px; min-width: 3px; }
.card-body { padding: 8px 10px; flex: 1; }
.news-meta { display: flex; justify-content: space-between; margin-bottom: 2px; }
.source { font-size: 11px; color: var(--color-accent); font-weight: 500; }
.time { font-size: 11px; color: var(--color-text-secondary); }
.news-card h3 { font-size: 13px; font-weight: 500; line-height: 1.4; margin: 2px 0; }
.card-tags { display: flex; gap: 4px; margin-top: 4px; }
.priority-tag { font-size: 10px; color: var(--color-negative, #ef4444); }
.sent-tag { font-size: 10px; font-weight: 500; }

/* ── Right / Detail ── */
.news-detail-panel { flex: 1; padding: 24px; overflow-y: auto; }
.detail-meta { display: flex; gap: 12px; margin-bottom: 8px; align-items: center; }
.tier { font-size: 11px; color: var(--color-text-secondary); border: 1px solid var(--color-border); padding: 1px 6px; border-radius: 3px; }
.detail h2 { font-size: 20px; margin-bottom: 12px; line-height: 1.3; }
.priority-badge { background: #ef4444; color: white; font-size: 11px; padding: 1px 6px; border-radius: 3px; margin-right: 6px; vertical-align: middle; }
.summary { color: var(--color-text-secondary); line-height: 1.7; font-size: 14px; }

/* ── Tags & tickers ── */
.detail-tags { display: flex; gap: 6px; margin-top: 12px; flex-wrap: wrap; }
.tag { font-size: 11px; padding: 2px 8px; border: 1px solid var(--color-border); border-radius: 12px; color: var(--color-text-secondary); }
.tickers { margin-top: 8px; display: flex; gap: 4px; flex-wrap: wrap; }
.ticker-chip { font-size: 11px; padding: 2px 8px; border-radius: 4px; background: var(--color-bg-tertiary); color: var(--color-accent); font-weight: 500; }
.threat-box { margin-top: 10px; padding: 8px 10px; border-radius: 4px; background: rgba(239, 68, 68, 0.1); border-left: 3px solid #ef4444; font-size: 12px; }

/* ── Analyze ── */
.analyze-section { margin-top: 16px; border-top: 1px solid var(--color-border); padding-top: 12px; }
.analyze-btn { padding: 6px 16px; border: 1px solid var(--color-accent); border-radius: 4px; background: transparent; color: var(--color-accent); cursor: pointer; font-size: 13px; }
.analyze-btn:hover { background: var(--color-accent); color: white; }
.analyze-btn:disabled { opacity: 0.5; cursor: not-allowed; }
.analyze-error { color: #ef4444; font-size: 12px; margin-top: 6px; }
.analysis-result { margin-top: 10px; padding: 10px; border-radius: 6px; background: var(--color-bg-tertiary); }
.analysis-summary { font-size: 13px; line-height: 1.5; }
.key-points { margin-top: 6px; padding-left: 16px; font-size: 13px; color: var(--color-text-secondary); }

/* ── Empty states ── */
.no-selection { display: flex; align-items: center; justify-content: center; height: 100%; color: var(--color-text-secondary); }
.loading { text-align: center; padding: 40px; color: var(--color-text-secondary); }
</style>
