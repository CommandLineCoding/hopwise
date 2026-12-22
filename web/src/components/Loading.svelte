<script lang="ts">
  // This page has no state. The element below is all there is.
</script>

<main class="loading" aria-busy="true">
  <p class="brand">Hopwise</p>
  <div class="box">
    <h1>Loading Hopwise</h1>
    <div class="bar" role="progressbar" aria-label="Loading"><span></span></div>
    <p>Starting the network engine.</p>
    <p class="muted">This takes a moment on the first visit. After that, Hopwise opens without a network connection.</p>
  </div>
</main>

<style>
  .loading {
    position: relative;
    min-height: 100%;
    padding: 28px 32px;
  }
  .brand {
    margin: 0;
    font-size: 17px;
    font-weight: 700;
  }
  .box {
    position: absolute;
    top: 38%;
    left: 50%;
    width: min(420px, calc(100% - 48px));
    transform: translateX(-50%);
  }
  h1 {
    margin: 0 0 14px;
    font-size: 24px;
    font-weight: 700;
  }
  .bar {
    height: 6px;
    margin-bottom: 16px;
    border-radius: 3px;
    background: var(--surface-3);
    overflow: hidden;
  }
  .bar span {
    display: block;
    width: 40%;
    height: 100%;
    border-radius: 3px;
    background: var(--accent);
    animation: slide 1.2s ease-in-out infinite;
  }
  p {
    margin: 0 0 10px;
    font-size: 14px;
  }
  .muted {
    color: var(--text-2);
  }
  @keyframes slide {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(260%);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .bar span {
      animation: none;
      width: 60%;
    }
  }
</style>
