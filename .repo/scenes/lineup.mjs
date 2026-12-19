import { groupDuplicates } from './src/lib/lineup.ts';

const feeds = Array.from({ length: 10000 }, (_, i) => [`FR | Station ${i} HD`, `Station ${i} UHD`]).flat();
const channels = groupDuplicates(feeds, (name) => name);
if (channels.length !== 10000 || channels[0].lead !== 'Station 0 UHD') throw Error('Unexpected lineup');
