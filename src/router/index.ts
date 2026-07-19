import { createRouter, createWebHistory } from 'vue-router'

const router = createRouter({
  history: createWebHistory(),
  routes: [
    {
      path: '/',
      redirect: '/login',
    },
    {
      path: '/login',
      name: 'login',
      component: () => import('@/screens/LoginScreen.vue'),
    },
    {
      path: '/markets',
      name: 'markets',
      component: () => import('@/screens/MarketsScreen.vue'),
    },
  ],
})

export default router
