import lib.code.version
import lib.code.packet
import lib.code.utils
import lib.download
import lib.extract

def generate():
    version_id = lib.code.version.get_version_id()
    packets_report = lib.extract.get_packets_report(version_id)

    pumpkin_stream_codecs = lib.extract.get_pumpkin_data(version_id, "stream_codecs")
    burger_data = lib.extract.get_burger_data_for_version(version_id)

    lib.code.packet.set_packets(packets_report)
    lib.code.packet.set_stream_codecs(pumpkin_stream_codecs, burger_data)

    lib.code.utils.fmt()

    print('Done!')

if __name__ == '__main__':
    generate()
