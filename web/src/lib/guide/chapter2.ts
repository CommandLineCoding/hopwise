import figConfig from '../../assets/guide/fig-config.webp';
import figPicker from '../../assets/guide/fig-picker.webp';
import figPorts from '../../assets/guide/fig-ports.webp';
import type { Chapter } from '../guide';

export const chapter2: Chapter = {
  n: 2,
  title: 'Building a topology',
  lead: 'This chapter shows how to place devices, join them with cables and give PCs their addresses.',
  sections: [
    {
      id: '2.1',
      num: '2.1',
      title: 'Placing devices',
      blocks: [
        {
          t: 'p',
          text: 'Open a category in the device picker, then a type. For a PC, choose End devices and PCs. For a switch, choose Network devices and Switches. Drag the model onto the canvas, or click it and then click the place where it should go. If you click on a device that is already on the canvas, the new device goes at the pointer, moved to the nearest free spot. A router keeps the ports it was chosen with, for example two Gigabit ports and two serial ports, however it is placed. Press Esc to cancel a placement that you have started.',
        },
        {
          t: 'figure',
          src: figPicker,
          alt: 'The device picker with Network devices and the Switches type selected.',
          label: 'Figure 2.1',
          caption: 'The device picker with the Switches type open.',
          width: 780,
        },
        {
          t: 'p',
          text: 'Each device gets the next free name of its kind: PC0, PC1, Switch0, and so on. To change a name, right-click the device and choose Rename. Names must be different from each other, ignoring capitals. To move a device, drag it. Devices snap to a grid of 24 units, and this can be turned off in Settings.',
        },
        {
          t: 'p',
          text: 'To work on several devices at once, hold Shift and click each one, or hold Shift and drag a box around them on the empty canvas. Shift and a click on a selected device takes it out again. Drag any one of them and the others move with it, and Delete removes them all. Undo brings them back in one step. While several devices are selected, the device panel is closed.',
        },
        {
          t: 'p',
          text: 'Ctrl C copies the selected devices, with their settings and the cables between them. Ctrl V pastes them on a clear spot nearby, with the next free names, and selects them so you can drag them where you want. A copy keeps the addresses of the original, and the Config tab warns about an address that two devices have, so give the copies their own addresses. A paste also works in another lab that you open in the same tab.',
        },
      ],
    },
    {
      id: '2.2',
      num: '2.2',
      title: 'Connecting devices',
      blocks: [
        {
          t: 'p',
          text: 'Choose Connections in the device picker. Auto, the default, picks the cable that works for the two devices. Straight and Cross-over let you choose the cable yourself. Click the first device, then the second. A PC has one port, so it is used at once. A switch shows a list of its ports, as in Figure 2.2, and you pick a free one.',
        },
        {
          t: 'figure',
          src: figPorts,
          alt: 'A list of the ports of Switch0, with fa0/1 to fa0/8 marked Free, while a cable is drawn from PC0.',
          label: 'Figure 2.2',
          caption: 'Choosing a port on the switch while a cable from PC0 is being drawn.',
          width: 560,
        },
        {
          t: 'p',
          text: 'Copper cables come in two kinds. A straight-through cable joins unlike ends, and a cross-over cable joins like ends. Table 2.1 lists the pairs that this version has.',
        },
        {
          t: 'table',
          head: ['Devices joined', 'Cable'],
          rows: [
            ['PC, laptop, server or router to switch, bridge or hub', 'Straight-through'],
            ['PC, laptop, server or router to another of these', 'Cross-over'],
            ['Switch, bridge or hub to another of these', 'Cross-over'],
          ],
        },
        {
          t: 'p',
          text: 'If the cable is the wrong kind, Hopwise draws the link as a red dashed line with red lights and tells you which cable to use. The link stays down and no frames cross it. To remove a cable, choose the Delete tool and click the cable. Cables are drawn with right angles, and a host leaves sideways while a switch is entered from above, below or the side, whichever route is clearer.',
        },
      ],
    },
    {
      id: '2.3',
      num: '2.3',
      title: 'Assigning addresses',
      blocks: [
        {
          t: 'p',
          text: 'Click a PC to open its panel, then choose the Config tab, shown in Figure 2.3. Enter an IPv4 address and a subnet mask. The prefix length appears beside the mask. A default gateway is optional. It has to be in the same subnet as the PC, or traffic to other networks has nowhere to go. Select Apply to use the settings.',
        },
        {
          t: 'figure',
          src: figConfig,
          alt: 'The Config tab of PC0 with the address 192.168.1.10 and the mask 255.255.255.0.',
          label: 'Figure 2.3',
          caption: 'The Config tab of a PC.',
          width: 440,
        },
        {
          t: 'p',
          text: 'Hopwise checks the entries as you type. An address needs four numbers from 0 to 255. A mask has to be a run of 1 bits followed by 0 bits. If you give an address and leave the mask empty, the classful mask for that address is used. An address that no host can have is refused with the reason: the network address, the broadcast address, loopback (127.0.0.0/8), multicast, the reserved range from 240.0.0.0 and 0.0.0.0. A /31 and a /32 have no network or broadcast address of their own, so every address in them is allowed. A default gateway that is not on the network of the PC is named, with the network and the addresses that would fit. If another device has the same address, the Config tab names it. That is allowed, because it is a useful thing to see: ARP gets an answer from one of the two, and the other cannot be reached. A PC can also take its address from a DHCP server, as section 3.7 describes.',
        },
      ],
    },
  ],
  summary: [
    'Drag a model from the picker onto the canvas, or click it and then click the canvas.',
    'Use a straight-through cable between unlike devices and a cross-over cable between like devices. Auto chooses for you.',
    'A PC needs an address and a mask before it can send. The gateway has to be in the same subnet.',
  ],
};
