import { createRouter, createWebHistory } from 'vue-router'

const router = createRouter({
  history: createWebHistory(),
  routes: [
    {
      path: '/',
      redirect: '/dashboard',
    },
    {
      path: '/login',
      name: 'login',
      component: () => import('@/screens/LoginScreen.vue'),
    },
    {
      path: '/dashboard',
      name: 'dashboard',
      component: () => import('@/screens/DashboardScreen.vue'),
    },
    {
      path: '/markets',
      name: 'markets',
      component: () => import('@/screens/MarketsScreen.vue'),
    },
    {
      path: '/news',
      name: 'news',
      component: () => import('@/screens/NewsScreen.vue'),
    },
    {
      path: '/portfolio',
      name: 'portfolio',
      component: () => import('@/screens/PortfolioScreen.vue'),
    },
  ],
})

export default router
