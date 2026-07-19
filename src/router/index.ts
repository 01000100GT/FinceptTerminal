import { createRouter, createWebHistory } from 'vue-router'

const router = createRouter({
  history: createWebHistory(),
  routes: [
    {
      path: '/',
      redirect: '/markets',
    },
    {
      path: '/markets',
      name: 'markets',
      component: () => import('@/screens/MarketsScreen.vue'),
    },
  ],
})

export default router
