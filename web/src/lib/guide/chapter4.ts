import figFrames from '../../assets/guide/fig-frames.webp';
import figTraffic from '../../assets/guide/fig-traffic.webp';
import type { Chapter } from '../guide';

export const chapter4: Chapter = {
  n: 4,
  title: 'Observing traffic',
  lead: 'This chapter describes how time runs in Hopwise, how to follow a frame along its cables, and where to read what each device handled.',
  sections: [
    {
      id: '4.1',
      num: '4.1',
      title: 'Realtime mode',
      blocks: [
        {
          t: 'p',
          text: 'Hopwise runs in Realtime mode. The simulated clock appears beside the packet list as hours, minutes and seconds. While frames are on cables, the clock runs slowly so that they can be followed. At the Normal speed, a frame takes about a quarter of a second to cross a cable. Change the speed in Settings, under Simulation.',
        },
        {
          t: 'p',
          text: 'When no frame is on a cable, the clock jumps to the next timer. The second between two pings costs no waiting, and the ARP retries are not slow. Simulation mode, described in section 4.5, stops the clock and steps from one event to the next.',
        },
      ],
    },
    {
      id: '4.2',
      num: '4.2',
      title: 'Following a frame',
      blocks: [
        {
          t: 'p',
          text: 'A frame on a cable is a dot. ARP frames are yellow and ICMP frames are blue. When a switch stores the source address of a frame, a note appears above it, such as "Learned 0001.4A00.0001 on fa0/1". When a PC stores an address in its ARP cache, a note appears above the PC.',
        },
        {
          t: 'figure',
          src: figFrames,
          alt: 'PC0, Switch0 and PC1 with notes about learned MAC addresses and ARP entries, and one blue dot on the cable to PC1.',
          label: 'Figure 4.1',
          caption: 'A ping between two PCs. The notes show what the switch and the PCs have just learned.',
          width: 1000,
        },
        {
          t: 'p',
          text: 'The order of events in a first ping is always the same. PC0 sends an ARP request to the broadcast address. The switch has not seen the destination yet, so it sends the request out of every other port. PC1 answers with a unicast reply, and the switch learns where PC1 is. PC0 then sends the echo request, which goes out of one port only, and the echo reply returns.',
        },
      ],
    },
    {
      id: '4.3',
      num: '4.3',
      title: 'The packet list',
      blocks: [
        {
          t: 'p',
          text: 'The envelope tool sends one echo request without a terminal. Choose the tool, click the source PC and then the destination PC. A row appears in the packet list with the status In progress. It changes to Successful when the reply returns, or to Failed when ARP gets no answer or the cable is down. Each row also lists the source, the destination, the type and the time at which the PDU was sent.',
        },
        {
          t: 'p',
          text: 'When a PDU fails, a message at the bottom of the workspace names the most likely cause. It checks, in order, whether the source has a cable, whether the cable is the right kind, whether both PCs have addresses, and whether they are in the same subnet. Delete all clears the list.',
        },
        {
          t: 'p',
          text: 'A PDU is one packet that you send. The dot in the Fire column shows how the last one ended, and it is a button: press it to send the same packet again, from the same device to the same one. The packet list is for the Logical view. In the Physical view, which has no tools for sending, it says so.',
        },
      ],
    },
    {
      id: '4.4',
      num: '4.4',
      title: 'Reading traffic on a device',
      blocks: [
        {
          t: 'p',
          text: 'The Traffic tab lists the frames that a device received and sent. Each entry has a time, a direction, a port, a type and one line that describes the frame, for example "Who has 192.168.1.11? Tell 192.168.1.10". A switch lists the ports a flooded frame left by. Pause freezes the list, Export capture saves it as a CSV file, and Clear empties it.',
        },
        {
          t: 'figure',
          src: figTraffic,
          alt: 'The Traffic tab of PC0 listing an ARP request, an ARP reply, and echo requests and replies.',
          label: 'Figure 4.2',
          caption: 'The Traffic tab of PC0 after a ping.',
          width: 440,
        },
      ],
    },
    {
      id: '4.5',
      num: '4.5',
      title: 'Simulation mode',
      blocks: [
        {
          t: 'p',
          text: 'Choose Simulation in the panel at the bottom right, or press Ctrl+M. The clock stops and the control bar appears at the top. Send a ping from a PC terminal or with the envelope tool, then press Next (or the right arrow) to move one event forward. An event is one device receiving one frame, or making one.',
        },
        {
          t: 'p',
          text: 'The event list on the right shows the time, the device the frame came from, the device it is at, and the protocol. An envelope on the canvas marks the current event. Click a row, or the envelope, to open the PDU window. The Layers tab gives one line for each layer going in and going out, with a short account of what the device did. The Inbound and Outbound tabs list the header fields of the frame.',
        },
        {
          t: 'p',
          text: 'Previous (the left arrow) goes back one event. Reset goes back to the moment simulation mode began. Play runs the events at the chosen speed and stops by itself when nothing else is waiting. The Show chips hide the rows of a protocol, such as ARP or ICMP, from the list. When a ping works, a card says how many events it took and offers Replay and Back to realtime.',
        },
        {
          t: 'p',
          text: 'The terminal text of a PC is not taken back when you go back an event. The tables and the ARP cache are.',
        },
      ],
    },
    {
      id: '4.6',
      num: '4.6',
      title: 'Capturing on a cable',
      blocks: [
        {
          t: 'p',
          text: 'Right-click a cable and choose Capture on this cable. A Capturing badge appears on the cable, and a panel lists every frame that crosses it with its number, time, source, destination, type and a one-line summary. Click a row to see its headers. Stop ends the capture, and Export saves the rows as a CSV file.',
        },
      ],
    },
  ],
  summary: [
    'Time runs slowly while frames are on cables and skips ahead when nothing is moving.',
    'Simulation mode stops the clock. Next and Previous move one event at a time, and a click on an event opens the layers and headers of its frame.',
    'Yellow dots are ARP frames and blue dots are ICMP frames. Notes show what was learned.',
    'The packet list shows each PDU and its result. The Traffic tab shows every frame a device handled.',
  ],
};
