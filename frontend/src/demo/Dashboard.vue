<script setup>
import { ref } from 'vue'
import TopPerformersCard from '@components/analytics/cards/TopPerformersCard.vue'
import RiskMetricsCard from '@components/analytics/cards/RiskMetricsCard.vue'

const view = ref('Overview')
const assets = [
  { symbol: 'AAA', name: 'Demo asset 1', returns: 8, pnl: 90, allocation: 15 },
  { symbol: 'BBB', name: 'Demo asset 2', returns: 5, pnl: 22, allocation: 35 },
  { symbol: 'CCC', name: 'Demo asset 3', returns: -2, pnl: -11, allocation: 20 },
  { symbol: 'DDD', name: 'Demo asset 4', returns: -1, pnl: -38, allocation: 30 },
]
const risk = {
  riskScore: 38, var95: 240, maxDrawdown: 9, volatility: 12,
  beta: 0.83, sharpeRatio: 1.2, sortinoRatio: 1.7, lastUpdated: new Date().toISOString(),
}
</script>

<template>
  <main class="min-h-screen bg-slate-950 text-white">
    <div class="mx-auto max-w-6xl px-4 py-10">
      <p class="text-teal-300">Moby Market · Research prototype</p>
      <h1 class="my-2 text-3xl font-semibold">Portfolio analytics</h1>
      <p class="text-slate-300">Demo data only. Nothing is deployed. Privacy features are mock-only.</p>
      <nav aria-label="Analytics views" class="my-6 flex flex-wrap gap-2">
        <button
          v-for="tab in ['Overview', 'Portfolio', 'Risk']"
          :key="tab"
          class="rounded-lg px-4 py-2 hover:bg-slate-700 aria-pressed:bg-teal-800"
          :aria-pressed="view === tab"
          @click="view = tab"
        >
          {{ tab }}
        </button>
      </nav>
      <div class="grid gap-5" :class="{ 'lg:grid-cols-2': view === 'Overview' }">
        <TopPerformersCard v-if="view !== 'Risk'" :data="assets" />
        <RiskMetricsCard v-if="view !== 'Portfolio'" :data="risk" />
      </div>
    </div>
  </main>
</template>

<style>
@import 'tailwindcss' source(none);
@source './*.vue';
@source '../components/analytics/cards';
@source '../components/ui';
</style>
