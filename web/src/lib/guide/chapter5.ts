import figShare from '../../assets/guide/fig-share.webp';
import { SHARE_EXAMPLE, SHARE_STEPS } from '../navigation';
import type { Chapter } from '../guide';

export const chapter5: Chapter = {
  n: 5,
  title: 'Saving and sharing',
  lead: 'This chapter describes how to keep a lab, how to send it to someone, and how to add one to the library.',
  sections: [
    {
      id: '5.1',
      num: '5.1',
      title: 'Lab files',
      blocks: [
        {
          t: 'p',
          text: 'Choose Save, then keep the lab file option, to download the lab as a `.clc` file. The file holds every device, cable, address, note and drawing. Open it again with Open file on the start page or in the main menu, or drop it onto the start page. The other option in the Save dialog writes a picture of the canvas as a PNG file, which is meant for lab reports. A picture cannot be opened again as a lab. To paste the picture into a document or a chat instead, choose Copy picture of the canvas in the main menu, or press Ctrl Shift C. Print lab report in the same menu first asks for your name, roll number and course, if the report is handed in. They are used for that report only, and Hopwise does not keep them or put them in a lab file or a link. The page then has the picture, the steps of a guided lab and their results, the devices, the cables, the configuration of each router and switch, and your notes, ready to print or save as a PDF.',
        },
        {
          t: 'p',
          text: 'A lab stays in the browser until you save it. Hopwise keeps a copy of each lab you work on in the Recent list on the start page, and the copy is updated as you edit. Two labs with the same name are listed separately, and a lab with nothing in it is not listed. A guided lab also remembers the steps you ticked and the pings that passed. If the tab closes before you save, the next visit offers to restore the lab, and each open tab keeps its own copy. Leaving a lab for the start page needs no confirmation, because the lab stays in Recent. Opening another lab or file over unsaved work asks first. If the browser will not store the copies, because its storage is full or blocked, Hopwise says so once. Save the lab as a file then, because a file is the only copy that can be opened on another computer. If the simulation engine stops by itself, Hopwise starts it again and loads the lab into it, and says so. Anything that was in flight at that moment is lost.',
        },
      ],
    },
    {
      id: '5.2',
      num: '5.2',
      title: 'Share links',
      blocks: [
        {
          t: 'p',
          text: 'Select Share link to get a link that holds the whole lab. The lab is compressed and written after the `#` sign of the address. Browsers do not send that part to a server, so nothing is uploaded. Whoever opens the link gets their own copy to change, and your copy stays as it is.',
        },
        {
          t: 'figure',
          src: figShare,
          alt: 'The Share this lab dialog with a link, a Copy link button and two switches.',
          label: 'Figure 5.1',
          caption: 'The Share this lab dialog.',
          width: 560,
        },
        {
          t: 'p',
          text: 'Two switches change the link. Include notes adds the notes and drawings from the canvas. Open in read-only mode makes the link open a copy that cannot be edited until the reader chooses to. A link that grows past about 8 000 characters is too long for many chat programs. In that case Hopwise suggests saving the lab as a file. If the browser does not allow Copy link, Hopwise shows the link so that you can copy it by hand. A link pasted into the address bar of a tab that is already open asks the same question as one that opens a new tab. A lab that opens read-only cannot be changed: notes, names, cables and devices are locked, and Hopwise says so once. Choose Save to keep a copy that can be edited.',
        },
      ],
    },
    {
      id: '5.3',
      num: '5.3',
      title: 'The lab library',
      blocks: [
        {
          t: 'p',
          text: 'The lab library lists ready-made labs for each unit of the course. In each unit the easiest lab comes first. A card shows the level and about how long the lab takes, and a lab whose steps you have all done is marked Finished. The search box on the start page looks at every lab in the library. Every lab opens with a guide on the left: its steps, the checks of the step to do now, and Check my work. A check can look at an address, a cable, a ping, a command, a capture on a cable, the Mail tab or a rack. When a step will not go, Give me a hint shows what to look at. Press again for More help, which says what fails, and then for Show the answer, which writes the step out. A step with no answer written stops at the second. Each lab has a short description of what it covers and a list of tasks. Open starts the lab in Hopwise, Copy link copies a share link for it, and Save as .clc downloads the file. Every lab in the library opens.',
        },
      ],
    },
    {
      id: '5.4',
      num: '5.4',
      title: 'Contributing a lab',
      blocks: [
        {
          t: 'p',
          text: 'The library is a folder of `.clc` files in the Hopwise repository on GitHub. Hopwise has no server, so there is no upload button. To add a lab, open a pull request.',
        },
        {
          t: 'steps',
          items: SHARE_STEPS,
        },
        {
          t: 'code',
          text: SHARE_EXAMPLE,
        },
      ],
    },
  ],
  summary: [
    'A .clc file holds a whole lab. A PNG is only a picture.',
    'A share link holds the lab after the # sign, so nothing is uploaded.',
    'Labs for the library are added to the repository with a pull request.',
  ],
};
