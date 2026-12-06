import { createApp } from 'vue';
import App from './App.vue';
import {
  applyStartupPreferences,
  loadApplicationPreferences,
} from './application-preferences.js';

// Step 6: jsesh-js integration - register @jsesh/editor Web Component
import '@jsesh/editor';

function mountApp() {
  try {
    const startupPreferences = loadApplicationPreferences();
    applyStartupPreferences(startupPreferences);
    const app = createApp(App, { startupPreferences });
    // Tell Vue not to treat <jsesh-editor> as a Vue component
    app.config.compilerOptions.isCustomElement = (tag) => tag === 'jsesh-editor' || tag.startsWith('jsesh-');
    app.config.errorHandler = (err, instance, info) => {
      console.error('Vue error:', err, info);
      // Show error in DOM
      const el = document.getElementById('app');
      if (el) {
        el.innerHTML = `<div style="color:red;padding:20px;font-family:monospace;">
          <h2>Vue Error</h2>
          <pre>${err.message || err}</pre>
          <pre>${info}</pre>
        </div>`;
      }
    };
    
    app.mount('#app');
    console.log('JSesh Vue app mounted successfully');
  } catch (err) {
    console.error('Failed to mount Vue app:', err);
    const el = document.getElementById('app');
    if (el) {
      el.innerHTML = `<div style="color:red;padding:20px;font-family:monospace;">
        <h2>Mount Error</h2>
        <pre>${err.message || err}</pre>
      </div>`;
    }
  }
}

// Mount immediately or on DOMContentLoaded
if (document.readyState === 'loading') {
  document.addEventListener('DOMContentLoaded', mountApp);
} else {
  mountApp();
}