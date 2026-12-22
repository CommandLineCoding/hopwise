<script lang="ts">
  import Inline from '../components/site/Inline.svelte';
  import { chapters, searchGuide } from '../lib/guide';
  import { openApp } from '../lib/navigation';
  import { link, router } from '../lib/router.svelte';

  let { chapter }: { chapter: number | null } = $props();

  const current = $derived(chapter === null ? null : chapters.find((c) => c.n === chapter) ?? null);
  let query = $state('');
  const hits = $derived(searchGuide(query));

  function goTo(ch: number, section: string) {
    query = '';
    router.go(`/guide/${ch}`);
    requestAnimationFrame(() => document.getElementById(`s${section}`)?.scrollIntoView());
  }
</script>

<div class="page">
  <header class="bar">
    <div class="brand">
      <a href="/about" {@attach link} class="name">Hopwise</a>
      <span class="slash" aria-hidden="true">/</span>
      <a href="/guide" {@attach link} class="crumb">Guide</a>
    </div>
    <div class="right">
      <div class="search">
        <input type="search" placeholder="Search the guide" aria-label="Search the guide" bind:value={query} />
        {#if query.trim()}
          <ul class="results island" role="listbox" aria-label="Search results">
            {#each hits as hit (hit.section)}
              <li role="option" aria-selected="false">
                <button onclick={() => goTo(hit.chapter, hit.section)}>
                  <strong>{hit.title}</strong>
                  <span>{hit.snippet}</span>
                </button>
              </li>
            {:else}
              <li class="none">Nothing in the guide matches "{query}".</li>
            {/each}
          </ul>
        {/if}
      </div>
      <a href="/" class="back" onclick={(e) => { e.preventDefault(); openApp(); }}>Back to my lab</a>
    </div>
  </header>

  <div class="body">
    <nav class="toc" aria-label="Contents">
      <h2>Contents</h2>
      <ul>
        {#each chapters as ch (ch.n)}
          <li>
            <a class={["chapter", { on: chapter === ch.n }]} href={`/guide/${ch.n}`} {@attach link} aria-current={chapter === ch.n ? 'page' : undefined}>{ch.n}&nbsp; {ch.title}</a>
            {#if chapter === ch.n}
              <ul class="subs">
                {#each ch.sections as s (s.id)}
                  <li><a href={`#s${s.id}`}>{s.num}&nbsp; {s.title}</a></li>
                {/each}
              </ul>
            {/if}
          </li>
        {/each}
      </ul>
    </nav>

    <main class="main">
      {#if current === null}
        <h1>Hopwise guide</h1>
        <p class="intro">
          This guide explains how to use Hopwise to build and study computer networks. It is written for students of a first course in computer networks and assumes familiarity with the OSI and TCP/IP reference models. Chapters 1 and 2 should be read in order. The remaining chapters may be read as needed.
        </p>
        {#each chapters as ch (ch.n)}
          <section class="contents-chapter">
            <h2><a href={`/guide/${ch.n}`} {@attach link}>Chapter {ch.n}&nbsp; {ch.title}</a></h2>
            <ul>
              {#each ch.sections as s (s.id)}
                <li><a href={`/guide/${ch.n}#s${s.id}`} {@attach link}>{s.num} {s.title}</a></li>
              {/each}
            </ul>
          </section>
        {/each}
      {:else}
        <p class="eyebrow">Chapter {current.n}</p>
        <h1>{current.title}</h1>
        <p class="lead">{current.lead}</p>

        {#each current.sections as s (s.id)}
          <section id={`s${s.id}`}>
            <h2>{s.num}&nbsp; {s.title}</h2>
            {#each s.blocks as b, i (i)}
              {#if b.t === 'p'}
                <p><Inline text={b.text} /></p>
              {:else if b.t === 'figure'}
                <figure>
                  <img src={b.src} alt={b.alt} loading="lazy" style:max-width="{b.width ?? 700}px" />
                  <figcaption><b>{b.label}</b>&nbsp; {b.caption}</figcaption>
                </figure>
              {:else if b.t === 'steps'}
                <ol class="steps">
                  {#each b.items as item, k (k)}
                    <li><span class="n">{String(k + 1).padStart(2, '0')}</span><span><Inline text={item} /></span></li>
                  {/each}
                </ol>
              {:else if b.t === 'code'}
                <pre>{b.text}</pre>
              {:else if b.t === 'table'}
                <table>
                  <thead><tr>{#each b.head as h (h)}<th>{h}</th>{/each}</tr></thead>
                  <tbody>
                    {#each b.rows as row, r (r)}
                      <tr>{#each row as cell, c (c)}<td><Inline text={cell} /></td>{/each}</tr>
                    {/each}
                  </tbody>
                </table>
              {/if}
            {/each}
          </section>
        {/each}

        <aside class="summary">
          <h3>Summary</h3>
          <ul>
            {#each current.summary as item (item)}<li>{item}</li>{/each}
          </ul>
        </aside>

        <nav class="pager" aria-label="Chapters">
          {#if current.n > 1}
            <a href={`/guide/${current.n - 1}`} {@attach link}>&larr; {chapters[current.n - 2].title}</a>
          {:else}
            <a href="/guide" {@attach link}>&larr; Contents</a>
          {/if}
          {#if current.n < chapters.length}
            <a href={`/guide/${current.n + 1}`} {@attach link}>{chapters[current.n].title} &rarr;</a>
          {/if}
        </nav>
      {/if}
    </main>
  </div>
</div>

<style>
  .page {
    min-height: 100%;
    background: var(--canvas);
  }
  .bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    height: 64px;
    padding: 0 32px;
    border-bottom: 1px solid var(--border);
    background: var(--surface);
  }
  .brand {
    display: flex;
    align-items: baseline;
    gap: 10px;
  }
  .name {
    color: var(--text);
    font-size: 17px;
    font-weight: 700;
    text-decoration: none;
  }
  .slash,
  .crumb {
    color: var(--text-2);
    font-size: 15px;
    text-decoration: none;
  }
  .right {
    display: flex;
    align-items: center;
    gap: 20px;
  }
  .search {
    position: relative;
  }
  .search input {
    width: 260px;
    height: 36px;
    padding: 0 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    background: var(--surface);
    font-size: 14px;
  }
  .search input:focus {
    border-color: var(--accent);
    outline: none;
  }
  .results {
    position: absolute;
    top: 42px;
    right: 0;
    z-index: 10;
    width: 380px;
    max-height: 420px;
    margin: 0;
    padding: 4px;
    list-style: none;
    overflow: auto;
    box-shadow: var(--shadow-menu);
  }
  .results button {
    display: flex;
    flex-direction: column;
    gap: 2px;
    width: 100%;
    padding: 8px 10px;
    border: 0;
    border-radius: var(--radius-key);
    background: transparent;
    text-align: left;
    font-size: 13px;
  }
  .results button:hover,
  .results button:focus-visible {
    background: var(--surface-2);
  }
  .results span {
    color: var(--text-2);
  }
  .none {
    padding: 10px;
    font-size: 13px;
    color: var(--text-2);
  }
  .back {
    color: var(--text-2);
    font-size: 15px;
    text-decoration: none;
    white-space: nowrap;
  }
  .back:hover {
    color: var(--text);
  }
  .body {
    display: flex;
    gap: 56px;
    max-width: 1180px;
    margin: 0 auto;
    padding: 48px 32px 96px;
  }
  .toc {
    position: sticky;
    top: 24px;
    flex: none;
    align-self: flex-start;
    width: 220px;
    font-size: 14px;
  }
  .toc h2 {
    margin: 0 0 8px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-2);
  }
  .toc ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .toc a {
    display: block;
    padding: 5px 0;
    color: var(--text);
    text-decoration: none;
  }
  .toc a:hover {
    color: var(--accent);
  }
  .toc .chapter.on {
    color: var(--accent);
    font-weight: 600;
  }
  .toc .subs {
    margin: 0 0 4px;
  }
  .toc .subs a {
    color: var(--text-2);
    font-size: 13.5px;
  }
  .main {
    flex: 1;
    min-width: 0;
    max-width: 760px;
  }
  h1 {
    margin: 0;
    font-size: 40px;
    line-height: 1.15;
    font-weight: 700;
    letter-spacing: -0.015em;
  }
  .eyebrow {
    margin: 0 0 8px;
    font-size: 14px;
    font-weight: 600;
    color: var(--text-2);
  }
  .intro,
  .lead {
    margin: 18px 0 28px;
    font-size: 17px;
    line-height: 1.65;
  }
  .lead {
    color: var(--text-2);
    font-size: 19px;
  }
  section[id] {
    scroll-margin-top: 24px;
  }
  h2 {
    margin: 36px 0 14px;
    font-size: 21px;
    font-weight: 600;
  }
  .main p {
    margin: 0 0 16px;
    font-size: 16.5px;
    line-height: 1.7;
  }
  figure {
    margin: 24px 0 28px;
  }
  figure img {
    display: block;
    width: 100%;
    height: auto;
    border: 1px solid var(--border);
    border-radius: var(--radius-card);
  }
  figcaption {
    margin-top: 8px;
    font-size: 14px;
    color: var(--text-2);
  }
  figcaption b {
    color: var(--text);
  }
  .steps {
    margin: 0 0 18px;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .steps li {
    display: flex;
    gap: 16px;
    font-size: 16.5px;
    line-height: 1.6;
  }
  .n {
    font-family: var(--font-mono);
    font-size: 14.5px;
    color: var(--text-2);
  }
  pre {
    margin: 0 0 18px;
    padding: 14px 16px;
    border: 1px solid var(--border);
    border-radius: var(--radius-card);
    background: var(--surface-2);
    overflow: auto;
    font-family: var(--font-mono);
    font-size: 13.5px;
    line-height: 1.55;
  }
  table {
    width: 100%;
    margin: 4px 0 20px;
    border: 1px solid var(--border);
    border-radius: var(--radius-card);
    border-collapse: separate;
    border-spacing: 0;
    overflow: hidden;
    font-size: 14.5px;
  }
  th {
    padding: 9px 14px;
    background: var(--surface-2);
    text-align: left;
    font-weight: 600;
  }
  td {
    padding: 9px 14px;
    border-top: 1px solid var(--border);
    vertical-align: top;
  }
  :global(code.inline) {
    font-family: var(--font-mono);
    font-size: 0.9em;
  }
  .summary {
    margin: 36px 0 0;
    padding: 18px 22px 8px;
    border-radius: var(--radius-card);
    background: var(--surface-2);
  }
  .summary h3 {
    margin: 0 0 10px;
    font-size: 16px;
  }
  .summary ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .summary li {
    position: relative;
    margin-bottom: 12px;
    padding-left: 20px;
    font-size: 16px;
    line-height: 1.5;
  }
  .summary li::before {
    content: '';
    position: absolute;
    left: 2px;
    top: 9px;
    width: 6px;
    height: 6px;
    border-radius: 1px;
    background: var(--text-2);
  }
  .pager {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    margin-top: 32px;
    padding-top: 20px;
    border-top: 1px solid var(--border);
    font-size: 15px;
  }
  .contents-chapter {
    padding: 22px 0 8px;
    border-top: 1px solid var(--border);
  }
  .contents-chapter h2 {
    margin: 0 0 10px;
    font-size: 18px;
  }
  .contents-chapter h2 a {
    color: var(--text);
    text-decoration: none;
  }
  .contents-chapter h2 a:hover {
    color: var(--accent);
  }
  .contents-chapter ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .contents-chapter li {
    margin-bottom: 10px;
    font-size: 15px;
  }
  .contents-chapter li a {
    color: var(--text-2);
    text-decoration: none;
  }
  .contents-chapter li a:hover {
    color: var(--accent);
  }
  @media (max-width: 900px) {
    .toc {
      display: none;
    }
    .body {
      padding: 32px 20px 64px;
    }
    .bar {
      padding: 0 16px;
    }
    .search input {
      width: 160px;
    }
    .results {
      width: 300px;
    }
    h1 {
      font-size: 32px;
    }
  }
</style>
