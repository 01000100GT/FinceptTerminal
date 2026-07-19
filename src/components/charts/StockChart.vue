<script setup lang="ts">
import { ref, onMounted, onUnmounted, watch } from 'vue'
import * as echarts from 'echarts'

const props = defineProps<{
  data: Array<{ timestamp: number; open: number; high: number; low: number; close: number; volume: number }>
  symbol?: string
}>()

const chartRef = ref<HTMLDivElement>()
let chart: echarts.ECharts | null = null
let fingerprint = ''

function needsRender(): boolean {
  const d = props.data
  if (d.length === 0) return fingerprint !== 'empty'
  const f = `${d.length}:${d[0].close}:${d[d.length - 1].close}`
  if (f === fingerprint) return false
  fingerprint = f
  return true
}

function render() {
  if (!chartRef.value) return
  if (!chart) {
    chart = echarts.init(chartRef.value)
  }

  const source = props.data.map(d => [d.timestamp, d.close, d.open, d.high, d.low, d.volume])

  chart.setOption({
    backgroundColor: 'transparent',
    tooltip: {
      trigger: 'axis',
      axisPointer: { type: 'cross' },
    },
    grid: [
      { left: '8%', right: '8%', top: '8%', height: '60%' },
      { left: '8%', right: '8%', top: '75%', height: '18%' },
    ],
    xAxis: [
      {
        type: 'category',
        data: props.data.map(d => new Date(d.timestamp * 1000).toLocaleDateString()),
        axisLine: { lineStyle: { color: '#30363d' } },
        axisLabel: { color: '#8b949e' },
        gridIndex: 0,
      },
      {
        type: 'category',
        gridIndex: 1,
        axisLabel: { show: false },
        axisLine: { show: false },
      },
    ],
    yAxis: [
      {
        type: 'value',
        scale: true,
        axisLine: { lineStyle: { color: '#30363d' } },
        splitLine: { lineStyle: { color: '#21262d' } },
        axisLabel: { color: '#8b949e' },
        gridIndex: 0,
      },
      {
        type: 'value',
        gridIndex: 1,
        splitLine: { show: false },
        axisLabel: { show: false },
      },
    ],
    series: [
      {
        type: 'candlestick',
        data: source,
        itemStyle: {
          color: '#3fb950',
          color0: '#f85149',
          borderColor: '#3fb950',
          borderColor0: '#f85149',
        },
        xAxisIndex: 0,
        yAxisIndex: 0,
      },
      {
        type: 'bar',
        data: props.data.map(d => d.volume),
        xAxisIndex: 1,
        yAxisIndex: 1,
        itemStyle: { color: '#58a6ff' },
      },
    ],
  })
}

watch(() => props.data, () => { if (needsRender()) render() }, { deep: false })

onMounted(() => {
  if (props.data.length > 0 && needsRender()) render()
})

onUnmounted(() => {
  chart?.dispose()
})

watch(chartRef, () => {
  if (chartRef.value && props.data.length > 0 && needsRender()) {
    render()
  }
})
</script>

<template>
  <div class="chart-wrapper">
    <div ref="chartRef" class="chart-container" />
    <div v-if="data.length === 0" class="empty">
      <p>Enter a symbol to view chart</p>
    </div>
  </div>
</template>

<style scoped>
.chart-wrapper {
  width: 100%;
  height: 400px;
  position: relative;
}
.chart-container {
  width: 100%;
  height: 100%;
}
.empty {
  display: flex;
  align-items: center;
  justify-content: center;
  height: 100%;
  color: var(--color-text-secondary);
}
</style>
