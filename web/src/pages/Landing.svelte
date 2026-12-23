<script lang="ts">
  import { onMount } from 'svelte';
  import heroDark from '../assets/site/hero-dark.webp';
  import heroLight from '../assets/site/hero-light.webp';
  import SiteFooter from '../components/site/SiteFooter.svelte';
  import SiteHeader from '../components/site/SiteHeader.svelte';
  import { startNewLab } from '../lib/actions';
  import { REPO_URL, ISSUES_URL } from '../lib/navigation';
  import { router } from '../lib/router.svelte';
  import { settings } from '../lib/settings.svelte';

  const features = [
    {
      title: 'Build a network',
      text: 'Drag PCs and switches onto the canvas from the picker at the bottom, then connect them with straight-through or cross-over cables. A cable of the wrong kind leaves the link down, as it does on real hardware.',
    },
    {
      title: 'Configure devices from a command line',
      text: 'PCs have a Linux-style shell with ip, arp and ping. Routers and switches will take a subset of Cisco IOS commands, so what you type matches your lab manual. That part is not built yet.',
    },
    {
      title: 'Watch packets move',
      text: 'Each frame is a dot on its cable. Yellow dots are ARP and blue dots are ICMP. A note appears when a switch learns a MAC address or a PC learns an ARP entry. Simulation mode stops the clock and steps through the events one at a time, with the layers of each frame and a capture on any cable.',
    },
    {
      title: 'Read the tables',
      text: 'Open a device to watch its MAC table or ARP cache change as traffic moves.',
    },
    {
      title: 'See what each device handled',
      text: 'Every device lists the frames it received and sent, one line each. Export the list as a CSV file to keep it with your lab report.',
    },
    {
      title: 'Save and share labs',
      text: 'Save a lab as a .clc file or copy a share link. The whole lab is packed into the link, so nothing is uploaded to a server.',
    },
  ];

  const steps = [
    'Open hopwise.commandlinecoding.in in a recent browser.',
    'Choose New lab for an empty canvas, or open an example lab.',
    'Drag two PCs and a switch onto the canvas and connect them.',
    'Give each PC an address, open its terminal and ping the other PC.',
    'Watch the ping. ARP goes out first, and the switch learns both addresses.',
  ];

  const topics: { name: string; ready: boolean }[][] = [
    [
      { name: 'OSI and TCP/IP layers', ready: false },
      { name: 'Ethernet, MAC addresses and switching', ready: true },
      { name: 'ARP', ready: true },
      { name: 'Wi-Fi and access points', ready: true },
      { name: 'IPv4 addressing and subnetting', ready: true },
    ],
    [
      { name: 'Routers and static routes', ready: true },
      { name: 'RIP', ready: true },
      { name: 'OSPF in one area', ready: true },
      { name: 'ICMP and ping', ready: true },
      { name: 'Traceroute', ready: true },
      { name: 'TCP and UDP', ready: true },
      { name: 'DHCP, DNS and NAT', ready: true },
      { name: 'HTTP', ready: true },
      { name: 'Email', ready: true },
      { name: 'Hubs, bridges and collision domains', ready: true },
    ],
  ];

  async function tryLab() {
    settings.tips = true;
    settings.save();
    router.go('/');
    await startNewLab();
  }


  onMount(() => {
    if (location.hash) document.getElementById(location.hash.slice(1))?.scrollIntoView();
  });
</script>

<div class="page">
  <SiteHeader nav={[
    { label: 'How to start', href: '#how-to-start' },
    { label: 'Course topics', href: '#course-topics' },
    { label: 'Source code', href: '#source-code' },
  ]} />

  <section class="hero">
    <h1>A network lab that runs in your browser</h1>
    <p class="lead">
      Hopwise lets you build small computer networks from PCs and switches, set addresses, run commands in a PC terminal and watch each frame move along its cable. It is made for students in a computer networks course. There is nothing to install and no account to create.
    </p>
    <div class="buttons">
      <a class="primary" href="/" onclick={(e) => { e.preventDefault(); router.go('/'); }}>Open Hopwise</a>
      <button onclick={() => void tryLab()}>Try the guided lab</button>
    </div>
    <p class="small">Works best on a laptop or desktop screen.</p>
  </section>

  <section class="shot" aria-label="A screenshot of Hopwise">
    <div class="frame">
      <img class="light" src={heroLight} alt="The Hopwise workspace in the middle of a ping between two PCs on a switch, with the PC terminal open." width="1200" height="750" />
      <img class="dark" src={heroDark} alt="The same workspace in the dark theme." width="1200" height="750" />
    </div>
  </section>

  <section class="block">
    <h2>What you can do</h2>
    <div class="features">
      {#each features as f (f.title)}
        <div>
          <h3>{f.title}</h3>
          <p>{f.text}</p>
        </div>
      {/each}
    </div>
  </section>

  <section class="block" id="how-to-start">
    <h2>How to start</h2>
    <ol class="steps">
      {#each steps as step, i (i)}
        <li><span class="n">{String(i + 1).padStart(2, '0')}</span><span>{step}</span></li>
      {/each}
    </ol>
  </section>

  <section class="block" id="course-topics">
    <h2>Course topics</h2>
    <p class="intro">Hopwise covers the parts of a first computer networks course that you can try out on a working network.</p>
    <div class="topics">
      {#each topics as column, i (i)}
        <ul>
          {#each column as topic (topic.name)}
            <li><i></i><span>{topic.name}</span>{#if !topic.ready}<small>planned</small>{/if}</li>
          {/each}
        </ul>
      {/each}
    </div>
    <p class="note">Some topics stay on paper, such as CRC, the sliding window protocol and congestion control. Hopwise does not try to simulate them. Topics marked planned are not in this version yet.</p>
  </section>

  <section class="block last" id="source-code">
    <h2>Source code</h2>
    <p class="intro">Hopwise is open source and part of the Command Line Coding community. The code is on GitHub, and bug reports and pull requests are welcome.</p>
    <a class="repo" href={REPO_URL} rel="noopener">github.com/commandlinecoding/hopwise</a>
  </section>

  <SiteFooter links={[
    { label: 'Contribute', href: '/about/contribute' },
    { label: 'Changes', href: '/about/changes' },
    { label: 'Privacy', href: '/about/privacy' },
    { label: 'Report a problem', href: ISSUES_URL, external: true },
  ]} />
</div>

<style>
  .page {
    display: flex;
    flex-direction: column;
    min-height: 100%;
    background: var(--canvas);
  }
  .hero,
  .shot,
  .block {
    width: 100%;
    max-width: 1040px;
    margin: 0 auto;
    padding-left: 24px;
    padding-right: 24px;
  }
  .hero {
    padding-top: 96px;
    padding-bottom: 56px;
  }
  h1 {
    max-width: 820px;
    margin: 0;
    font-size: 48px;
    line-height: 56px;
    font-weight: 700;
    letter-spacing: -0.015em;
  }
  .lead {
    max-width: 720px;
    margin: 20px 0 0;
    font-size: 19px;
    line-height: 30px;
    color: var(--text-2);
  }
  .buttons {
    display: flex;
    gap: 12px;
    flex-wrap: wrap;
    margin-top: 32px;
  }
  .buttons a,
  .buttons button {
    display: inline-flex;
    align-items: center;
    height: 44px;
    padding: 0 20px;
    border: 1px solid var(--border);
    border-radius: var(--radius-card);
    background: var(--surface);
    color: var(--text);
    font-size: 15px;
    font-weight: 600;
    text-decoration: none;
  }
  .buttons .primary {
    border-color: var(--accent);
    background: var(--accent);
    color: var(--on-accent);
  }
  .buttons a:hover,
  .buttons button:hover {
    filter: brightness(0.96);
  }
  .small {
    margin: 20px 0 0;
    font-size: 14px;
    color: var(--text-2);
  }
  .shot {
    padding-bottom: 96px;
  }
  .frame {
    padding: 8px;
    border: 1px solid var(--border);
    border-radius: var(--radius-dialog);
    background: var(--surface);
  }
  .frame img {
    display: block;
    width: 100%;
    height: auto;
    border-radius: var(--radius-float);
  }
  .frame .dark {
    display: none;
  }
  @media (prefers-color-scheme: dark) {
    :global(:root:not([data-theme='light'])) .frame .light {
      display: none;
    }
    :global(:root:not([data-theme='light'])) .frame .dark {
      display: block;
    }
  }
  :global(:root[data-theme='dark']) .frame .light {
    display: none;
  }
  :global(:root[data-theme='dark']) .frame .dark {
    display: block;
  }
  .block {
    padding-top: 72px;
    padding-bottom: 72px;
    border-top: 1px solid var(--border);
    max-width: none;
  }
  .block > * {
    max-width: 992px;
    margin-left: auto;
    margin-right: auto;
  }
  .block.last {
    padding-bottom: 96px;
  }
  h2 {
    margin: 0 auto 20px;
    font-size: 28px;
    line-height: 36px;
    font-weight: 700;
    letter-spacing: -0.01em;
  }
  .features {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
    gap: 36px 40px;
    padding-top: 12px;
  }
  h3 {
    margin: 0 0 8px;
    font-size: 18px;
    line-height: 26px;
    font-weight: 600;
  }
  .features p {
    margin: 0;
    font-size: 16px;
    line-height: 25px;
    color: var(--text-2);
  }
  .steps {
    margin: 0;
    padding: 4px 0 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .steps li {
    display: flex;
    gap: 16px;
    font-size: 17px;
    line-height: 26px;
  }
  .n {
    font-family: var(--font-mono);
    font-size: 15px;
    color: var(--text-2);
  }
  .intro {
    margin: 0 auto 20px;
    max-width: 992px;
    font-size: 17px;
    line-height: 27px;
    color: var(--text-2);
  }
  .intro,
  .note {
    max-width: 720px;
  }
  .block > .intro,
  .block > .note {
    margin-left: auto;
    margin-right: auto;
  }
  .topics {
    display: flex;
    gap: 40px;
    flex-wrap: wrap;
    padding-top: 4px;
  }
  .topics ul {
    flex: 0 0 340px;
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .topics li {
    display: flex;
    align-items: center;
    gap: 12px;
    font-size: 17px;
    line-height: 26px;
  }
  .topics i {
    flex: none;
    width: 6px;
    height: 6px;
    border-radius: 1px;
    background: var(--accent);
  }
  .topics small {
    font-size: 12.5px;
    color: var(--text-2);
  }
  .note {
    margin-top: 20px;
    font-size: 16px;
    line-height: 25px;
    color: var(--text-2);
  }
  .repo {
    font-family: var(--font-mono);
    font-size: 15px;
  }
  @media (max-width: 720px) {
    .hero {
      padding-top: 48px;
    }
    h1 {
      font-size: 34px;
      line-height: 40px;
    }
    .lead {
      font-size: 17px;
      line-height: 27px;
    }
    .shot {
      padding-bottom: 56px;
    }
    .block {
      padding-top: 48px;
      padding-bottom: 48px;
    }
    .topics ul {
      flex-basis: 100%;
    }
  }
</style>
